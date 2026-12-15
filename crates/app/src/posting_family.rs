//! The family door at post (#530): an op made on one machine and then
//! remounted onto steel that cannot run it (an EDM, a lathe under a
//! milling op) is refused by name - never posted in a dialect its
//! machine does not speak. The same law as the create-time
//! `family_gate`, read again over the program the post is about to emit.
//!
//! Provenance: our own rule (the umbrella #290's design notes D1-D3:
//! an EDM runs no milling or turning op); split out of `posting` so the
//! posting module does not grow.

use flecs_ecs::prelude::*;

use crate::model;
use crate::operation::OpParams;

/// Refuse the first program op whose family its setup's machine does
/// not admit, naming the op, its kind and the machine kind - or whose
/// kind mounts no library tool and has no post section of its own
/// (#532/#533: only the Wire Contour's, `posting_wire`, is built).
///
/// # Errors
/// `"<op>: a <kind> operation cannot run on its setup's <machine> machine - ..."`,
/// or `"<op>: a <kind> operation has no post section yet - nothing is posted"`.
pub(crate) fn family_at_post(world: &World, ops: &[(String, Entity)]) -> Result<(), String> {
    for (name, e) in ops {
        if let Some(op) = model::operation_of(world, e) {
            let machine = crate::machine::kind_of_setup(world, op.setup.as_deref());
            // #3406: a part-in-spindle setup's own door, by its own words.
            if let Some(Err(why)) = crate::part_in_spindle::door(world, op.setup.as_deref(), &op.params) {
                return Err(format!("{name}: {why}"));
            }
            if let Some(why) = misfit_of(world, &op, machine) {
                return Err(format!("{name}: {why} - mount a machine that runs it, or suppress the operation"));
            }
            // #1453 / #5137: a left-hand tap is not refused here. Its
            // records state `PARAM TapHand left` (`posting::op_streams_by`),
            // and the post engine refuses it by name for each script
            // without `leftHandTapping = true`.
            // #532/#533: an op that mounts no tool posts only as its own
            // kind's section - the Wire Contour's (`posting_wire`), whose
            // condition word only a wire EDM post voices; any other
            // tool-less kind is refused by name, never posted (and before
            // any tool is read: it has none).
            if !op.params.kind().info().mounts_tool() && !matches!(op.params, OpParams::WireContour(_)) {
                return Err(format!(
                    "{name}: a {} operation has no post section yet - nothing is posted",
                    op.params.kind()
                ));
            }
        }
    }
    Ok(())
}

/// The family law for one operation (#5489): why its setup's machine
/// cannot run it, or `None` when it fits. The same reading the post
/// refuses on (`family_at_post`), so a surface that flags an op never
/// disagrees with the post. A part-in-spindle setup answers through its
/// own door and is not judged here.
#[must_use]
pub fn misfit(world: &World, entity: &Entity) -> Option<String> {
    let op = model::operation_of(world, entity)?;
    let machine = crate::machine::kind_of_setup(world, op.setup.as_deref());
    misfit_of(world, &op, machine)
}

fn misfit_of(world: &World, op: &crate::schema::Operation, machine: crate::machine::Kind) -> Option<String> {
    if crate::part_in_spindle::active(world, op.setup.as_deref()) || op.params.kind().info().admits(machine) {
        return None;
    }
    Some(format!("a {} operation cannot run on its setup's {} machine", op.params.kind(), machine.label()))
}
