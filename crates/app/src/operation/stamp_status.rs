//! The derived status of an operation (Ok, Stale, Never, Failed) and why it
//! reads Stale, moved out of `stamp.rs` unchanged (#3164, 400-line files).
//! Provenance: our own staleness design (`stamp`), M3.1 C.

use super::*;

/// Derived status of one entity: never stored, always recomputed from the
/// cache, the stamp and the live world (AGENTS.md: commands own fields).
#[must_use]
pub fn status_of(world: &World, entity: &flecs_ecs::prelude::Entity) -> OpStatus {
    crate::rest::as_posted(|| status_in_the_program(world, entity))
}

fn status_in_the_program(world: &World, entity: &flecs_ecs::prelude::Entity) -> OpStatus {
    let Some(op) = model::operation_of(world, entity) else {
        return OpStatus::Never;
    };
    let name = model::name_of(world, entity).unwrap_or_default();
    // #4480: a failure record for the inputs as they are now comes first.
    // A record about the program ahead applies while it is still not ready.
    if super::super::failure_of(world, entity).is_some_and(|f| {
        Some(f.stamp) == op_stamp(world, &op, &name)
            && (!f.ahead || super::super::rest_op::ahead_not_ready(world, &name, &op))
    }) {
        return OpStatus::Failed;
    }
    if !model::toolpath_nonempty(world, entity) {
        return OpStatus::Never; // no cache or a cache with no moves is no cache
    }
    match (op.stamp, op_stamp(world, &op, &name)) {
        (Some(stored), Some(now)) if stored == now && !super::super::lifted_links::at_a_copy(world, entity, &name) => OpStatus::Ok,
        _ => OpStatus::Stale,
    }
}

/// Why an operation reads Stale, phrased for a user who can act on it
/// (M3.1 C). The stamp is a single digest, so it cannot itself say what
/// moved; this asks the world the cheap live questions instead - the
/// ones whose answer is true independent of history: is the tool still
/// there, does each referenced entity still exist, does each picked
/// feature id still exist in its entity's live geometry, can every
/// height still resolve. When none of them fires, the honest answer is
/// the general one: something the generation read has changed. None
/// when the operation is not Stale.
#[must_use]
pub fn stale_reason(
    world: &flecs_ecs::prelude::World,
    entity: &flecs_ecs::prelude::Entity,
) -> Option<String> {
    if status_of(world, entity) != OpStatus::Stale {
        return None;
    }
    let op = model::operation_of(world, entity)?;
    match model::find_by_name(world, &op.tool) {
        None => return Some(format!("its tool '{}' no longer exists", op.tool)),
        Some(t) if !model::is_tool(world, &t) => {
            return Some(format!("'{}' is no longer a tool", op.tool));
        }
        _ => {}
    }
    if super::super::lifted_links::at_a_copy(world, entity, &model::name_of(world, entity).unwrap_or_default()) {
        return Some("its links were lifted for its own place only, and a pattern folder now copies it".into());
    }
    if let OpParams::WireContour(w) = &op.params
        && let Err(why) = super::super::wire_op::condition_of(world, op.setup.as_deref(), &op.tool, w)
    {
        return Some(why);
    }
    if let Some(why) = super::stamp_stale::source_stale_reason(world, op.setup.as_deref(), &op.src) {
        return Some(why);
    }
    for h in collect_heights(&op.params) {
        if let Some(missing) =
            missing_source(world, op.setup.as_deref(), Some(&op.src), h.reference)
        {
            return Some(format!("a height is measured from {missing}"));
        }
    }
    if let Some(why) = area_stale_reason(world, &op) {
        return Some(why);
    }
    // M3.1 D: the program ahead is the LAST question, and reaching it
    // forces the answer: every own-input question above came back
    // clean while the stamp still mismatches, so a cutting
    // predecessor's recorded path is what moved - whatever its own
    // status reads.
    if super::super::drill_prior::reads_prior(&op.params)
        && let Some(name) = model::name_of(world, entity)
        && let Some(why) = crate::rest::prior_stale(world, &name, op.setup.as_deref())
    {
        return Some(why);
    }
    Some("the geometry or tool inputs changed since it was generated".into())
}
