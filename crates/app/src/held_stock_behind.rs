//! What the readers of one block do not see (#10010): the cuts and the metal before an own stock in the same
//! hold.
//!
//! - [`Program::way`]: the rest chain starts at a clip and reads the uncut block there. The simulation can bring in
//!   another body: with cuts of a setup before, or with metal beside that block.
//! - [`block_before_the_cuts`]: the other way round. The body is cut, and the block where the carry starts is not.
//!
//! Provenance: our own design.

use std::cell::OnceCell;
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::begins::Start;
use super::{Held, ahead, begins, first_open, memo, piece, taken, tol_of, uncut};
use crate::active_program::OpList;
use crate::geometry::{Aabb, Point3, transform_point};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::stock_sim::{self, Body};
use crate::{model, setup, setup_relative, setup_stock};

/// The rounding of a transform, mm. A fixture is judged to 0.01 mm: two blocks that differ by more than
/// rounding are two blocks.
const ROUNDING: f64 = 1e-6;

/// What the program says to each setup, read one time for all of them.
pub(crate) struct Program<'w> {
    pub(crate) world: &'w World,
    cuts: OnceCell<Vec<String>>,
    finest: OnceCell<Result<f64, String>>,
}

/// The way of the stock into a setup, beside the one of the rest chain.
pub(crate) enum Way {
    /// The chain has the same block and the same cuts.
    InTheChain,
    /// Another one can come in, from here. Only its body says what is clear of it: a box round it is not enough. A
    /// tilt reads the body again up to some cells outside its block, and a fixture near such a body is not judged
    /// (#8503), however the boxes lie.
    Real(Start),
    /// It cannot be read: why.
    Unknown(String),
}

impl<'w> Program<'w> {
    pub(crate) fn new(world: &'w World) -> Self {
        Self { world, cuts: OnceCell::new(), finest: OnceCell::new() }
    }

    /// The same for the seat check: the grid is sized by the tools alone, so an operation with no path yet, in this
    /// setup or in a later one, takes no body away. The post reads the paths, and names such an operation itself.
    pub(crate) fn by_the_tools(world: &'w World) -> Self {
        Self { finest: OnceCell::from(Ok(finest_by_the_tools(world))), ..Self::new(world) }
    }

    /// The body that the simulation brings into `setup`, by the operations before it.
    ///
    /// # Errors
    /// Those of [`Self::body`].
    pub(crate) fn incoming(&self, setup: &str) -> Result<Option<Arc<Body>>, String> {
        let first = setup::first(self.world).ok_or("there is no setup")?;
        self.body(setup, &Start { setup: first, whole: false, picked: false })
    }

    /// The way that the simulation brings the stock into `setup`, where the rest chain starts in `chain`. With no
    /// `chain` it starts at `setup` itself: the part can come back into the hold where it was cut, and that is a
    /// clip too.
    pub(crate) fn way(&self, setup: &str, chain: Option<&str>) -> Way {
        let world = self.world;
        let Some((name, _)) = taken(world, Some(setup)) else { return Way::InTheChain };
        let Some((origin, _, _)) = setup_stock::carried_origin_stock(world, Some(&name)) else {
            return setup_stock::carry_refusal(world, &name).map_or(Way::InTheChain, Way::Unknown);
        };
        let cuts = self.cuts.get_or_init(|| begins::cut_in(world));
        let start = begins::from(world, cuts, &origin, &name);
        if start.setup == chain.unwrap_or(&name) {
            return Way::InTheChain;
        }
        Way::Real(start)
    }

    /// The body that comes into `setup` from `start`. `None`: nothing cut or clips it, and the check of the uncut
    /// stock reads it; or an operation has no current toolpath, and the post holds that itself.
    ///
    /// # Errors
    /// Each refusal of the simulation, also of a cut in a later setup: it sizes the grid.
    pub(crate) fn body(&self, setup: &str, start: &Start) -> Result<Option<Arc<Body>>, String> {
        let world = self.world;
        let ops = ahead(world, Some(&start.setup), setup);
        if first_open(world, &ops).is_some() {
            return Ok(None);
        }
        let finest = self.finest.get_or_init(|| finest(world)).clone()?;
        let read = || {
            let planned = stock_sim::plan_ops(world, &ops)?;
            if planned.is_empty() && !start.whole { Ok(None) } else { start.bring(world, &planned, setup, finest).map(|b| Some(Arc::new(b))) }
        };
        // An uncut block has a body only where the stock is made of it, so that is in the key.
        let key = memo::sum(world, &start.setup, setup, &ops).map(|sum| (sum ^ memo::machines(world, &start.setup, setup), finest.to_bits(), start.whole));
        memo::body_or(key, read)
    }
}

/// The radius that sizes the grid of the simulation: the smallest cutter of the whole program. A clip ends on a
/// line of that grid, so a body on another grid has other metal beside the clip.
fn finest(world: &World) -> Result<f64, String> {
    stock_sim::plan_program(world).map(|all| all.iter().map(|p| p.radius).fold(f64::INFINITY, f64::min))
}

/// The same by the tools alone, as `plan_ops` sizes a mill cutter: a stock is carried on a mill only. A fit is made
/// before the last cut has a path, and the seat check asks this for each setup, so it reads no path.
pub(super) fn finest_by_the_tools(world: &World) -> f64 {
    let radius = |e: &flecs_ecs::prelude::Entity| {
        let op = model::operation_of(world, e).filter(|op| stock_sim::cut_of(world, op) == stock_sim::Cut::Counted)?;
        let tool = model::tool_of(world, &model::find_by_name(world, &op.tool)?)?;
        let radius = crate::operation::thread_op::sim_radius(&tool, &op.params).ok()?;
        // The pilot of a counterbore is a cutter of its own there (#4990).
        Some(camcraft_tools::hole_kinds::pilot(&tool).map_or(radius, |(pilot, _)| radius.min(pilot)))
    };
    crate::active_program::active(world).iter().filter_map(|(_, e)| radius(e)).fold(f64::INFINITY, f64::min)
}

fn corners(b: &Aabb, turn: &Location) -> [Point3; 8] {
    std::array::from_fn(|i| {
        let corner = Point3::new([b.min.x, b.max.x][i & 1], [b.min.y, b.max.y][i >> 1 & 1], [b.min.z, b.max.z][i >> 2 & 1]);
        transform_point(corner, turn.pos, turn.rot)
    })
}

/// Is the block of `first` inside the block of `chain`? Only a box that is square to the axes fills its bounds.
pub(crate) fn fits(world: &World, first: &str, chain: &str) -> Option<bool> {
    let room = model::stock_world_aabb_for(world, Some(chain))?;
    let shape = model::stock_def_of(world, &setup::stock_entity(world, Some(chain))?)?;
    let StockShape::Box { dx, dy, dz } = shape else { return Some(false) };
    let size = [room.max.x - room.min.x, room.max.y - room.min.y, room.max.z - room.min.z];
    if (size[0] * size[1] * size[2] - dx * dy * dz).abs() > 1e-9 * dx * dy * dz {
        return Some(false);
    }
    let block = setup_stock::effective_stock_aabb(world, Some(first))?;
    let turn = setup_relative::transform_between(world, first, chain).ok()?;
    let within = |v: f64, low: f64, high: f64| v >= low - ROUNDING && v <= high + ROUNDING;
    let inside = |p: &Point3| within(p.x, room.min.x, room.max.x) && within(p.y, room.min.y, room.max.y) && within(p.z, room.min.z, room.max.z);
    Some(corners(&block, &turn).iter().all(inside))
}

/// The uncut block where the carry into `declared` starts, when nothing cuts it from there on and the stock starts
/// in a setup before it. `None` in each other case: [`super::rough`] reads that block then, or its cuts.
///
/// # Errors
/// It cannot be read.
pub(crate) fn block_before_the_cuts(world: &World, declared: &str) -> Result<Option<Held>, String> {
    let Some((name, from)) = taken(world, Some(declared)) else { return Ok(None) };
    let Some((origin, raw, turn)) = setup_stock::carried_origin_stock(world, Some(&name)) else { return Ok(None) };
    let cut = |first: &str| ahead(world, Some(first), &name).iter().any(|(_, e)| begins::cuts(world, e));
    if cut(&origin) || begins::from(world, &begins::cut_in(world), &origin, &name).setup == origin {
        return Ok(None);
    }
    let read = || uncut(world, Some(&origin), &turn).and_then(|(body, whole)| piece::keep(world, &name, &from, body, Some(whole)));
    let kept = memo::or_read(memo::Key::of(world, &origin, &name, &OpList::default()), read)??;
    Ok(Some(Held { tol: tol_of(&kept.body), own: false, pieces: kept.pieces, kept, from, raw_low: raw.min.z }))
}
