//! A stock that would stand at an angle in a vise after a step: the jaws would meet it on
//! edges, and nobody clamps a block so. The contact is judged and not the angle
//! (`vise_grip::on_faces`): a round stock turns by any angle, a hexagon by 60 degrees, a
//! block by quarters.
//!
//! - **The stock that is in the vise** is judged ([`after_a_turn`]), and not what the document
//!   has after the turn: a box is made square again round the turned part (`stock_follow`), and
//!   a cut stock at an angle is known to a grid cell only. So the jaws are turned back to it.
//! - **The plain turn** of the part, without the vise, asks nothing of this.
//!
//! Provenance: our own reading of our own stock; flat jaws on flat faces are public shop
//! practice.

use flecs_ecs::prelude::World;

use super::rehearsal::placed_in;
use crate::geometry::{Point3, transform_inverse_point, transform_point};
use crate::held_stock::{Held, Plan};
use crate::stock::StockShape;
use crate::stock_follow::is_square;
use crate::vise::ViseParams;
use crate::vise_grip::{self, DUST, around};
use crate::vise_print::stock_print;
use crate::{model, setup, setup_align};

const ON_EDGES: &str = "a jaw would meet an edge of it and no flat face";
const WAY_OUT: &str = "turn the part by 90 degrees, or without the vise";

/// Do the jaws of vise `p`, with its frame on `plan` at the height `floor`, meet `h` on faces?
///
/// # Errors
/// They do not, or the stock cannot be read.
pub(super) fn on_faces(h: &Held, p: &ViseParams, plan: &Plan, floor: f64) -> Result<(), String> {
    let met = vise_grip::on_faces(h, plan, (floor, floor + vise_grip::jaw_reach(p)), around(0.0, p.jaw_width))?;
    if met { Ok(()) } else { Err(ON_EDGES.to_owned()) }
}

/// The refusal `why` of a turn, with what to do when it is one for edges.
pub(super) fn with_the_way_out(why: String) -> String {
    if why.ends_with(ON_EDGES) { format!("{why}: {WAY_OUT}") } else { why }
}

/// Would the jaws of the vises `names`, as they stand in `then` after a turn of the part, meet
/// `before` on faces: the stock that is in them, turned with the part?
///
/// # Errors
/// They would not, or it cannot be read: by the name of the vise, with what to do.
pub(super) fn after_a_turn(world: &World, before: &Held, then: &World, setup: &str, names: &[String]) -> Result<(), String> {
    // A stock that stays while the part turns in it is the same block at the jaws.
    if before.is_own() && stock_print(world, Some(setup)) == stock_print(then, Some(setup)) {
        return Ok(());
    }
    let part = |w: &World| setup_align::stored(w, setup).unwrap_or_default();
    let turn = setup_align::compose(part(then), setup_align::inverse(part(world)));
    let back = |p: Point3| transform_inverse_point(p, turn.pos, turn.rot);
    let shape = setup::stock_entity(world, Some(setup)).and_then(|e| model::stock_def_of(world, &e));
    let block = before.is_own() && matches!(shape, Some(StockShape::Box { .. }));
    for v in placed_in(then, Some(setup)).iter().filter(|v| names.contains(&v.name)) {
        let Some(p) = v.def.vise.as_ref() else { continue };
        let at = |x: f64, z: f64| back(transform_point(Point3::new(x, 0.0, z), v.at.pos, v.at.rot));
        let (floor, along, top) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, vise_grip::jaw_reach(p)));
        let upright = (along.z - floor.z).abs() <= DUST && (top.x - floor.x).hypot(top.y - floor.y) <= DUST;
        let met = match Plan::through((floor.x, floor.y), (along.x, along.y)).filter(|_| upright) {
            Some(plan) => {
                let z = (floor.z.min(top.z), floor.z.max(top.z));
                vise_grip::on_faces(before, &plan, z, around(0.0, p.jaw_width)).map_err(|why| format!("'{}': {why}", v.name))?
            }
            // It was laid on a side: a block has faces at the jaws when its axes lie along them.
            None => !block || is_square(turn.rot),
        };
        if !met {
            return Err(format!("the jaws of '{}' would meet edges of the turned stock and no flat face: {WAY_OUT}", v.name));
        }
    }
    Ok(())
}
