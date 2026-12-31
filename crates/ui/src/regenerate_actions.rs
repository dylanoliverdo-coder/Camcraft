//! The ribbon's two regeneration commands, one entry point each (#6827); our own design, the shape of `actions.rs`.

use camcraft_app::operation::{OpStatus, status_of};
use camcraft_app::{model, setup};

use crate::state::{CommandKind, State};

/// Regenerate the Stale operations in one undo unit.
pub(crate) fn regenerate_stale(state: &mut State) {
    state.pending.push_back(CommandKind::RegenerateAll);
}

/// The Stale operations of the setup `ctx`, in program order.
pub(crate) fn stale_of_setup(state: &State, ctx: Option<&str>) -> Vec<String> {
    stale(state, |inside| inside, ctx)
}

fn stale(state: &State, keep: impl Fn(bool) -> bool, ctx: Option<&str>) -> Vec<String> {
    let w = &state.world;
    setup::operation_order(w)
        .into_iter()
        .filter(|(_, e)| status_of(w, e) == OpStatus::Stale)
        .filter(|(_, e)| {
            let declared = model::operation_of(w, e).and_then(|op| op.setup);
            keep(ctx.is_none_or(|name| setup::belongs(w, declared.as_deref(), name)))
        })
        .map(|(name, _)| name)
        .collect()
}

/// Regenerate the Stale operations of the setup `ctx`, in one undo unit. The
/// other setups keep theirs, unless a new cut of this one moves their stock.
pub(crate) fn regenerate_stale_of_setup(state: &mut State, ctx: Option<&str>) {
    state.pending.push_back(CommandKind::RegenerateSetup(ctx.map(str::to_owned)));
}

/// The Stale operations that the run of the setup `ctx` leaves alone.
pub(crate) fn stale_elsewhere(state: &State, ctx: Option<&str>) -> Vec<String> {
    stale(state, |inside| !inside, ctx)
}

/// Regenerate every operation, fresh or stale, in one undo unit.
pub(crate) fn regenerate_all(state: &mut State) {
    state.pending.push_back(CommandKind::RegenerateProgram);
}
