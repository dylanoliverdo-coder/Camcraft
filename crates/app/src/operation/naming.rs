//! One free-name rule for every new-operation naming site (#6882): the
//! first free `<label><n>` serial, by the same door as each fresh name
//! (`row_names::is_free`: entities, model groups, shared geometry and the
//! names that the rows of the operation list show, #8984).
//! The UI quick-add and the MCP sites each kept a copy before; the same
//! request gave different names, one copy checked with a weaker door,
//! and the unbounded copies looped forever on a fully taken range.
//!
//! Provenance: our own naming law (M9.1) over `row_names::is_free`.

use flecs_ecs::prelude::World;

use crate::row_names;

/// The first free name `label1`, `label2`, ... or `None` when no serial
/// in `1..=u32::MAX` is free. One rule for every site (#6882): the
/// caller refuses with the label named and never reuses a taken name.
/// The serial is bounded, so a fully taken range refuses instead of
/// looping forever.
#[must_use]
pub fn free_name(world: &World, label: &str) -> Option<String> {
    free_name_avoiding(world, label, &[])
}

/// As [`free_name`], also skipping the names a batch has already planned:
/// the hole-group batch reserves each name as it plans it, inside one
/// undo step.
#[must_use]
pub fn free_name_avoiding(world: &World, label: &str, reserved: &[String]) -> Option<String> {
    (1..=u32::MAX)
        .map(|serial| format!("{label}{serial}"))
        .find(|candidate| row_names::is_free(world, candidate) && !reserved.contains(candidate))
}