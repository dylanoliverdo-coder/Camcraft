//! What the program ahead surely took from the stock of an operation, over a field of the caller that covers that stock (#10179). An
//! upper bound of the material stays one when cuts are left out, so each cut that cannot be read here is left out: our own design
//! notes, no vendor material consulted.
//!
//! [`super::PriorPlan::simulate_sure`] refuses a stock that is carried from the setup before, and the one of `setup_sure` leaves out
//! each cut of the setups before. A turn that keeps the tool axis upright keeps such a cut a sure one, so it is moved and counted.

use flecs_ecs::prelude::World;

use super::copies::{Credited, credited, declares, turns_after};
use super::{Ahead, atoms, nose_tips};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{self, CarryTurn, Dexel, SimOp, first_posed};

/// Float noise of a turn, mm for each mm of height.
const NOISE: f64 = 1e-9;

/// `dex` less what the operations ahead of `name` in the program that posts surely cut from it, as each copy of a pattern folder has
/// it. `dex` covers the stock of `setup` before each of these cuts, in the frame of that setup.
///
/// # Errors
/// A refused carry, or a cut that the column grid refuses.
pub(crate) fn less_the_sure_cuts(world: &World, name: &str, setup: Option<&str>, mut dex: Dexel) -> Result<Dexel, String> {
    let (Credited::Whole(chain) | Credited::Copies(chain, _, _)) = credited(world, name, setup, true)?;
    // A block that the setup declares over the carried stock was not there for the setups before.
    let first = if declares(world, &chain).is_some() { chain.segments.len().saturating_sub(1) } else { 0 };
    let turns = turns_after(&chain);
    let ops = chain.segments.into_iter().zip(&turns).skip(first).flat_map(|(s, t)| s.ops.into_iter().filter_map(move |a| turned(a, t)));
    let ahead: Vec<Ahead> = ops.collect();
    let tips = nose_tips(&ahead);
    let ops: Vec<SimOp> = atoms(&ahead, &tips).iter().map(|(op, _)| *op).collect();
    stock_sim::simulate_sure(&mut dex, &ops).map_err(|e| e.to_string())?;
    Ok(dex)
}

/// `a` after `turns`; `None` where it is no cut of the program, or no upright one.
pub(super) fn turned(mut a: Ahead, turns: &[CarryTurn]) -> Option<Ahead> {
    if !a.cut || a.suppressed || first_posed(&a.moves).is_some() {
        return None;
    }
    let at = |p: Point3| turns.iter().fold(p, |p, t| t.apply(p));
    let (o, up) = (at(Point3::new(0.0, 0.0, 0.0)), at(Point3::new(0.0, 0.0, 1.0)));
    let upright = (up.x - o.x).abs() <= NOISE && (up.y - o.y).abs() <= NOISE && up.z > o.z;
    if !upright {
        return None;
    }
    if turns.is_empty() {
        return Some(a);
    }
    // An arc in a vertical plane can leave that plane. The sure cut leaves it out in each case.
    a.moves.retain(|m| m.arc.is_none_or(|arc| arc.plane.is_xy()));
    for m in &mut a.moves {
        (m.from, m.to) = (at(m.from), at(m.to));
        if let Some(arc) = &mut m.arc {
            let c = at(Point3::new(arc.center.x, arc.center.y, 0.0));
            arc.center = Point2::new(c.x, c.y);
        }
    }
    Some(a)
}
