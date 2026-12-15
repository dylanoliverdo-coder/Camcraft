//! Whether a shown operation's cached path is not current (#6441), for the
//! heights key's label.
//!
//! Provenance: our own view code over the operation status; no external code
//! or vendor material.

use camcraft_app::model;

use crate::state::State;

/// #6441: does the viewport draw a cached path that is not current? Stale,
/// or Failed with a cached path (the earlier path stays on screen). Read
/// the way the Browser row reads it (`OperationState`, which calls
/// `status_of` each frame): no list is built, and only a shown path is asked.
#[must_use]
pub(crate) fn shown_stale_path(state: &State) -> bool {
    use camcraft_app::operation::{OpStatus, status_of};
    use flecs_ecs::prelude::*;
    let mut found = false;
    state.world.each_entity::<(&camcraft_app::schema::Name, &camcraft_app::schema::Operation)>(|e, (name, _)| {
        let id: Entity = *e;
        if found || !crate::path_overlay::path_shown(state, &name.0, &id) {
            return;
        }
        #[cfg(test)]
        STATUS_READS.with(|c| c.set(c.get() + 1));
        found = match status_of(&state.world, &id) {
            OpStatus::Stale => true,
            OpStatus::Failed => model::toolpath_nonempty(&state.world, &id),
            _ => false,
        };
    });
    found
}

#[cfg(test)]
thread_local! {
    /// Status reads made by [`shown_stale_path`] (the pin: a hidden or unshown path costs none).
    pub(crate) static STATUS_READS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
