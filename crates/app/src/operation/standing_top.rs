//! #9164: the stock that stands in a setup with "Its own stock" in the hold of
//! the setup before it. The new block takes only the material over its own
//! outline away, so the rest stands round it to its old height. The first
//! traverse of an operation comes from an unknown X/Y and goes over all of it.
//!
//! The stock is the one of the program sim ([`crate::rest::standing_stock`]).
//! Where the sim refuses the program ahead, and for a setup before the first
//! cut that only a probe or an undercut runs in, it is the uncut blocks that
//! the stock comes from: no cut makes a block higher. A declared round counts to its
//! true round there, not to its mesh, which is inside it (#9404).
//!
//! Provenance: our own design over our own program sim.

use std::sync::{Arc, PoisonError};

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Point3, Triangle, transform_point};
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;
use crate::stock_sim::{Columns, Dexel, TiltRead};

/// The corners of the stock that stands, by the digest of the program ahead
/// that made it.
pub(crate) type StandingCorners = std::sync::Mutex<std::collections::HashMap<u64, Arc<Vec<Point3>>>>;

/// The stocks that are kept: one for each setup of a usual document.
const KEPT: usize = 8;

/// The corners of the stock that stands in `setup` when the program gets to
/// `op_name`: no point of that stock is higher than the highest of them, along
/// any axis. Empty when the setup's own stock is all there is.
pub(super) fn corners(world: &World, op_name: &str, setup: Option<&str>) -> Vec<Point3> {
    let Some(into) = crate::setup::effective(world, setup).filter(|s| setup_stock::previous(world, s).is_some()) else { return Vec::new() };
    let blocks = blocks(world, op_name, &into);
    let points = |keep: &dyn Fn(&Block) -> bool| blocks.iter().filter(|b| b.read && keep(b)).flat_map(|b| b.corners).collect::<Vec<_>>();
    // The rest chain counts no cut behind a clip: what stands there is uncut.
    let Some(key) = crate::rest::clipped_digest(world, op_name, setup) else { return points(&|b| b.clipped) };
    let cache = super::first_traverse_live::cache_of(world).standing;
    let kept = cache.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
    let cut = match kept {
        Some(cut) => cut,
        // A refusal is not kept: the digest does not say that a cut ahead was
        // generated since.
        None => {
            let Ok(Some(grid)) = crate::rest::standing_stock(world, op_name, setup, f64::INFINITY, TiltRead::Covering) else { return points(&|_| true) };
            let floor = blocks.iter().filter(|b| b.read).flat_map(|b| b.corners).map(|p| p.z).fold(f64::INFINITY, f64::min);
            let cut = Arc::new(hull(&grid, floor));
            let mut kept = cache.lock().unwrap_or_else(PoisonError::into_inner);
            if kept.len() >= KEPT {
                kept.clear();
            }
            kept.insert(key, Arc::clone(&cut));
            cut
        }
    };
    // The walk of the sim starts on the block that its first setup stands on: its
    // own, or the one it takes from a setup before it. A block before that one is
    // not in the walk.
    let order = crate::setup::names(world);
    let first = crate::rest::standing_start(world, op_name, setup)
        .map(|s| setup_stock::effective_stock_setup(world, Some(&s)).unwrap_or(s))
        .map_or(0, |s| crate::setup::rank(&order, Some(&s)));
    let mut out = points(&|b| b.clipped && b.rank < first);
    out.extend(cut.iter().copied());
    out
}

/// #9330: the corners of the uncut blocks that `setup` takes from the setups
/// before it, with no block of its own on the way. Empty when no operation ahead
/// of `op_name` runs in an earlier setup: the program then starts in this one.
pub(super) fn carried_uncut(world: &World, op_name: &str, setup: Option<&str>) -> Vec<Point3> {
    let Some(into) = crate::setup::effective(world, setup) else { return Vec::new() };
    let order = crate::setup::names(world);
    if entered(world, op_name, &order).is_none_or(|first| first >= crate::setup::rank(&order, Some(&into))) {
        return Vec::new();
    }
    blocks(world, op_name, &into).iter().filter(|b| !b.clipped).flat_map(|b| b.corners).collect()
}

/// The points of `grid` that can be the highest along an axis: in each row the
/// upper hull of its cells, and the two ends of the row at `floor` (an axis can
/// point down). A column stands for its whole cell.
fn hull(grid: &Dexel, floor: f64) -> Vec<Point3> {
    let cols = Columns::of_grid(grid);
    let half = 0.5 * cols.cell();
    let mut out = Vec::new();
    for iy in 0..cols.ny() {
        let mut row: Vec<Point3> = Vec::new();
        for ix in 0..cols.nx() {
            let z = cols.top_at(ix, iy);
            if !z.is_finite() {
                continue;
            }
            let c = cols.center(ix, iy);
            for x in [c.x - half, c.x + half] {
                let p = Point3::new(x, c.y, z);
                // The middle one of three is out when it is on or under the
                // line between the other two.
                while let [.., a, b] = row[..]
                    && (b.x - a.x) * (p.z - a.z) >= (b.z - a.z) * (p.x - a.x)
                {
                    row.pop();
                }
                row.push(p);
            }
        }
        if let (Some(a), Some(b), true) = (row.first().copied(), row.last().copied(), floor.is_finite()) {
            row.extend([Point3::new(a.x, a.y, floor), Point3::new(b.x, b.y, floor)]);
        }
        out.extend(row.iter().flat_map(|p| [-half, half].map(|dy| Point3::new(p.x, p.y + dy, p.z))));
    }
    out
}

/// An uncut block that the stock of a setup comes from.
pub(super) struct Block {
    /// As it stands in the setup that is asked for.
    pub(super) corners: [Point3; 8],
    /// A setup after it took a block of its own in the same hold.
    pub(super) clipped: bool,
    /// The place of its setup in the setup order.
    pub(super) rank: usize,
    /// The law reads it. Else it is behind an own stock, where the program ahead
    /// runs in no setup, and [`super::empty_block`] gives a note (#9357).
    pub(super) read: bool,
}

/// The place in `order` of the first setup that the program ahead of `op_name`
/// runs in.
fn entered(world: &World, op_name: &str, order: &[String]) -> Option<usize> {
    crate::setup::operation_order(world)
        .iter()
        .take_while(|(n, _)| n != op_name)
        .filter(|(_, e)| !crate::active_program::is_suppressed(world, e))
        .filter_map(|(_, e)| crate::program_entry::effective_setup(world, e))
        .map(|s| crate::setup::rank(order, Some(&s)))
        .min()
}

/// The blocks that the stock of `into` comes from, back to the last new block. The
/// law reads them to the own stock before which the program ahead of `op_name` runs
/// in no setup. The cut of a refused carry is not known, but the part goes with it, so its
/// block counts.
pub(super) fn blocks(world: &World, op_name: &str, into: &str) -> Vec<Block> {
    let order = crate::setup::names(world);
    let rank = |s: &str| crate::setup::rank(&order, Some(s));
    let entered = entered(world, op_name, &order);
    // Where the law does not read, only a block that was set counts, as stock and
    // as a clip.
    let mut read = true;
    let (mut out, mut clips, mut clipped, mut at) = (Vec::new(), Vec::<String>::new(), false, into.to_owned());
    while let Some(before) = setup_stock::previous(world, &at) {
        if setup_stock::between(world, &before, &at) == StockSource::Own {
            let stands = setup_stock::same_hold(world, &before, &at)
                && crate::stock_sim::carry::one_machine(world, &before, &at).is_ok();
            if !stands {
                break;
            }
            clipped = true;
            if read || is_set(world, &at) {
                clips.push(at);
            }
            read = read && entered.is_some_and(|first| first <= rank(&before));
        }
        // A setup that takes what the one before it leaves has no block: its
        // own is a copy.
        if (read || is_set(world, &before))
            && setup_stock::effective(world, &before) != Some(StockSource::FromPrevious)
            && let Some(b) = super::round_top::block_box(world, &before)
            && let Some(corners) = left_of(world, &before, into, corners_of(&b), &clips)
        {
            out.push(Block { corners, clipped, rank: rank(&before), read });
        }
        at = before;
    }
    out
}

/// [`entered`] in the setup order of the document.
pub(crate) fn first_entered(world: &World, op_name: &str) -> Option<usize> {
    entered(world, op_name, &crate::setup::names(world))
}

/// Whether `setup` has a block of its own when the program runs no operation in it
/// (#9357): its own stock was set there, or it is the first setup. A copy
/// that nobody edited is no block of its own: the block that it was made of
/// counts, and the copy can be an old one.
fn is_set(world: &World, setup: &str) -> bool {
    setup_stock::effective(world, setup) != Some(StockSource::FromPrevious)
        && crate::setup::stock_entity(world, Some(setup)).is_some()
        && (setup_stock::previous(world, setup).is_none() || setup_stock::has_declared_stock(world, Some(setup)))
}

pub(crate) fn corners_of(b: &Aabb) -> [Point3; 8] {
    std::array::from_fn(|i| Point3::new([b.min.x, b.max.x][i & 1], [b.min.y, b.max.y][(i >> 1) & 1], [b.min.z, b.max.z][i >> 2]))
}

/// What is left of the block `corners` of `from`, as it stands in `into`. A clip
/// to a box that is as wide takes it down to the top of that box; `None` when it
/// is then all inside that box.
fn left_of(world: &World, from: &str, into: &str, corners: [Point3; 8], clips: &[String]) -> Option<[Point3; 8]> {
    const SAME: f64 = 1e-3;
    let mapped = |points: [Point3; 8], a: &str, b: &str| {
        crate::setup_relative::transform_between(world, a, b).ok().map(|t| points.map(|p| transform_point(p, t.pos, t.rot)))
    };
    for clip in clips {
        let (Some(b), Some(here)) = (upright_box(world, clip), mapped(corners, from, clip)) else { continue };
        let wide = here.iter().all(|p| p.x >= b.min.x - SAME && p.x <= b.max.x + SAME && p.y >= b.min.y - SAME && p.y <= b.max.y + SAME);
        if !wide {
            continue;
        }
        if here.iter().all(|p| p.z >= b.min.z - SAME) {
            return None;
        }
        return mapped(here.map(|p| Point3::new(p.x, p.y, p.z.min(b.max.z))), clip, into);
    }
    mapped(corners, from, into)
}

/// The own block of `setup` when it fills the box round it: a box with its sides
/// along the axes, or a model of one.
pub(crate) fn upright_box(world: &World, setup: &str) -> Option<Aabb> {
    let e = crate::setup::stock_entity(world, Some(setup))?;
    let volume = match crate::model::stock_def_of(world, &e)? {
        StockShape::Box { dx, dy, dz } => dx * dy * dz,
        StockShape::Cylinder { .. } => return None,
        StockShape::FromModel { .. } => filled_box(&crate::model::facets_of(world, &e)?)?,
    };
    let b = crate::model::stock_world_aabb_for(world, Some(setup))?;
    // A turned box has a larger box round it.
    let round = (b.max.x - b.min.x) * (b.max.y - b.min.y) * (b.max.z - b.min.z);
    (round <= volume * (1.0 + 1e-6)).then_some(b)
}

/// The volume of the box round `facets` when they are the surface of that box and
/// nothing more. Each facet is on one side of the box and the surface is closed,
/// so it goes round the box a whole number of times; the volume says one time.
/// The volume alone is no proof: a body inside another one counts two times, and
/// can stand for a gap (#9164).
fn filled_box(facets: &[Triangle]) -> Option<f64> {
    const ON: f64 = 1e-6;
    let axes = |p: Point3| [p.x, p.y, p.z];
    let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(axes) {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    let on_a_side = |t: &Triangle| {
        let points = [t.a, t.b, t.c].map(axes);
        (0..3).any(|i| [min[i], max[i]].iter().any(|side| points.iter().all(|p| (p[i] - side).abs() <= ON)))
    };
    let volume = (max[0] - min[0]) * (max[1] - min[1]) * (max[2] - min[2]);
    let origin = Point3::new(min[0], min[1], min[2]);
    let once = (facets.iter().map(|t| signed_volume(t, origin)).sum::<f64>().abs() - volume).abs() <= 1e-6 * volume;
    (volume > 0.0 && once && facets.iter().all(on_a_side) && closed(facets)).then_some(volume)
}

/// Whether each edge is used as often in one direction as in the other.
fn closed(facets: &[Triangle]) -> bool {
    // Adding 0.0 makes one key of 0.0 and -0.0.
    let key = |p: Point3| [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits());
    let mut open = std::collections::HashMap::<_, i64>::new();
    for t in facets {
        for (a, b) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (a, b) = (key(a), key(b));
            let (edge, way) = if a <= b { ((a, b), 1) } else { ((b, a), -1) };
            *open.entry(edge).or_default() += way;
        }
    }
    open.values().all(|n| *n == 0)
}

/// The volume between a facet and `o`.
fn signed_volume(t: &Triangle, o: Point3) -> f64 {
    let [a, b, c] = [t.a, t.b, t.c].map(|p| Point3::new(p.x - o.x, p.y - o.y, p.z - o.z));
    (a.x * (b.y * c.z - b.z * c.y) - a.y * (b.x * c.z - b.z * c.x) + a.z * (b.x * c.y - b.y * c.x)) / 6.0
}
