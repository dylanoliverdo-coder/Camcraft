//! The touch of "Probe work offset" on another part than the one that was cut (#9854).
//!
//! In the same hold the probe expects the height that the cut of an earlier setup left (#8770): the part
//! was not moved, and "Its own stock" is there without a pick. The pick says that another part lies there.
//! That part does not have the cuts of before, so the probe touches at another height than it expects, and
//! it moves the work offset by the difference. A post alarms only over the tolerance of the probe, and the
//! user types that.
//!
//! ## The laws here
//!
//! - **Each difference holds the post** that is in the numbers of the program. A post script of the user
//!   need not check the tolerance.
//! - **Only a pick.** Without one the answer is the one of #8770, and nothing is held. A pick in a setup
//!   before the probe counts for each setup after it in that hold: that part still lies there.
//! - **Only a touch that sets Z.** The cuts before do not move where a probe in X or Y expects a wall: the
//!   user types that size.
//! - **The height is read from the path**, so what is held is what would be posted. The height of the other
//!   part is the one of its block with the cuts from its setup on (`rest::standing_from`).
//! - The program cannot know if it is the same part. The line names the way out for both, except where a
//!   user set the block by hand: that one stands over the part that was cut, so to take it over is no way.
//!
//! Provenance: our own design.

use flecs_ecs::prelude::World;

use crate::commands::setup_probe::find_setup_probe;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::operation::OpParams;
use crate::probing::{ProbeDir, ProbeMode};
use crate::setup_stock_copy::{length, program_setups, touch_of};
use crate::stock_sim::{auto_cell, route};
use crate::{model, rest, setup_stock};

/// One line for each setup of the program whose probe expects another height than the picked own stock has.
#[must_use]
pub(crate) fn program_problems(world: &World) -> Vec<String> {
    program_setups(world).iter().filter_map(|(setup, _)| problem(world, setup)).collect()
}

fn problem(world: &World, setup: &str) -> Option<String> {
    let (before, other) = route::picked_on_the_way(world, None, setup)?;
    let (probe, touch) = touch_of(world, setup)?;
    let there = match top_of_other(world, setup, &other, touch)? {
        Ok(top) if posted(top) == posted(touch.z) => return None,
        Ok(top) => format!("the top of that part is at Z {}", length(top)),
        Err(why) => format!("the top of that part is not known ({why})"),
    };
    let same = if setup_stock::has_declared_stock(world, Some(&other)) {
        String::new()
    } else {
        format!("if it is the same part, let '{other}' take what '{before}' leaves behind, or if it is another part, ")
    };
    Some(format!(
        "{probe}: 'Probe work offset' of setup '{setup}' expects the stock at Z {}, with the cuts of an earlier setup, but the own \
         stock of '{other}' was picked, and {there} - on another part the probe sets a wrong work offset: {same}turn off 'Probe work \
         offset' in '{setup}'",
        length(touch.z)
    ))
}

/// A height as a program has it: three decimals.
fn posted(z: f64) -> f64 {
    (z * 1e3).round()
}

/// The top at `touch` of the part that lies in `other`, when the program comes into `setup`. `None` where the
/// probe does not set Z, or where nothing before `other` was cut: the probe expects that part then.
fn top_of_other(world: &World, setup: &str, other: &str, touch: Point3) -> Option<Result<f64, String>> {
    let name = find_setup_probe(world, setup)?;
    let op = model::find_by_name(world, &name).and_then(|e| model::operation_of(world, &e))?;
    if !matches!(op.params, OpParams::Probe { mode: ProbeMode::Face, dir: ProbeDir::ZNeg, .. }) {
        return None;
    }
    let radius = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e))?.diameter * 0.5;
    let grid = rest::standing_from(world, &name, other, setup, radius).transpose()?;
    Some(grid.and_then(|grid| {
        let floor = setup_stock::effective_stock_aabb(world, Some(setup)).ok_or("the setup has no stock")?.min.z;
        grid.touch_top(Point2::new(touch.x, touch.y), floor, auto_cell(radius, 0.0, 0.0))?.ok_or_else(|| "no material stands there".to_owned())
    }))
}
