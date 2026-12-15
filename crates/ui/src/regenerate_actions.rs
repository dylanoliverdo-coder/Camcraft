//! The ribbon's two regeneration commands, one entry point each (#6827); our own design, the shape of `actions.rs`.

use crate::state::{CommandKind, State};

/// Regenerate the Stale operations in one undo unit.
pub(crate) fn regenerate_stale(state: &mut State) {
    state.pending.push_back(CommandKind::RegenerateAll);
}

/// Regenerate every operation, fresh or stale, in one undo unit.
pub(crate) fn regenerate_all(state: &mut State) {
    state.pending.push_back(CommandKind::RegenerateProgram);
}
