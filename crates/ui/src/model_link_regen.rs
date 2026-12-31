//! #6721: the regeneration after a link-triggered re-import. With the
//! per-user preference on, the import that the link check queued is marked
//! (`LinkWatch::queued`); as it lands, the operations that are Stale before
//! the update are noted, and after the update the rest of the Stale
//! operations regenerate as "Regenerate all stale" does, with the noted
//! ones spared (`RegenerateBatch::sparing`): a Stale op from another cause
//! is left for the user. The regeneration is its own undo step after the
//! update's. It waits while a generation runs, and an undo of the update
//! (or another update of the model) before it starts drops it. It never
//! posts or saves.
//! Provenance: our own code over our own commands.

use std::path::Path;

use camcraft_app::model;
use camcraft_app::operation::{self, OpStatus};
use flecs_ecs::prelude::World;

use crate::state::State;

/// A landed link update whose regeneration has not started.
pub(super) struct Due {
    /// The model whose file changed, for the status line.
    name: String,
    /// The operations that were Stale before the update.
    spared: Vec<String>,
    /// The model's revision that the update landed at.
    rev: u64,
}

/// The names of the Stale operations, in program order.
fn stale_ops(world: &World) -> Vec<String> {
    camcraft_app::setup::operation_order(world)
        .into_iter()
        .filter(|(_, e)| operation::status_of(world, e) == OpStatus::Stale)
        .map(|(name, _)| name)
        .collect()
}

impl State {
    /// As an import of `file` lands, before it is written: when the link
    /// check queued it and the preference is on, the changed model's name
    /// and the operations Stale now. `None` for any other import. The mark
    /// goes either way, so it never reaches a later import.
    pub(crate) fn link_import_landing(&mut self, file: Option<&Path>) -> Option<(String, Vec<String>)> {
        let (path, name) = self.link_watch.queued.take()?;
        (self.regenerate_linked && file == Some(path.as_path())).then(|| (name, stale_ops(&self.world)))
    }

    /// The link check's update landed: regenerate now, or when the running
    /// generation ends.
    pub(crate) fn link_update_landed(&mut self, (name, spared): (String, Vec<String>)) {
        let rev = rev_of(&self.world, &name);
        self.link_watch.due = Some(Due { name, spared, rev });
        start_due(self);
    }

    /// The import the link check queued was dropped (Cancel, another
    /// document).
    pub(crate) fn forget_link_import(&mut self) {
        self.link_watch.queued = None;
        self.link_watch.due = None;
    }
}

/// The revision of the model `name` (0: no such model).
fn rev_of(world: &World, name: &str) -> u64 {
    model::find_by_name(world, name).map_or(0, |e| model::rev_of(world, &e))
}

/// Start the due regeneration when nothing runs. Dropped when the
/// preference went off or the model is no longer at the update's revision
/// (an undo of the update, another update).
pub(super) fn start_due(state: &mut State) {
    let Some(due) = state.link_watch.due.as_ref() else { return };
    if !state.regenerate_linked || due.rev != rev_of(&state.world, &due.name) {
        state.link_watch.due = None;
        return;
    }
    if state.gen_jobs.busy() || state.import_in_progress() {
        return;
    }
    let Some(due) = state.link_watch.due.take() else { return };
    if stale_ops(&state.world).iter().all(|n| due.spared.contains(n)) {
        return;
    }
    // No count here: a round can add an op. The result says how many.
    let lead = format!("{}: its file changed - imported again, regenerating its Stale operations", due.name);
    *state.status = lead.clone();
    state.regenerate_sparing(due.spared);
    if !state.gen_jobs.busy() {
        // It ran here and now: the result follows the lead on one line. A
        // batch on the worker says its result when it lands.
        *state.status = format!("{lead} - {}", state.status);
    }
}
