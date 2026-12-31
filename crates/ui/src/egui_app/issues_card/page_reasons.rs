//! The Issues rows of page lines that no longer print a reason (#6300, UI
//! audit #6292 group B): the Align to Z plane pick of a model, and the
//! Boundary group of a kind without a machining area. The page shows a
//! state word and "see Issues"; the reason is here. Derived at read time
//! from what the page already holds, so nothing grows.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::{State, UiTarget};

/// The rows of the open page, if any.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let mut out = Vec::new();
    if let Some(d) = crate::model_align_pick::live(state) {
        let fix = || Fix::ShowModel(d.model.clone());
        if let Some(why) = &d.refusal {
            out.push(IssueRow { level: Level::Failed, cause: format!("Align {} to Z plane: the pick was not taken: {why}", d.model), fix: fix(), op: None, say: Default::default() });
        }
        // An empty pick is the start of the work, so a Note; a pick that the
        // solve refuses is a failure.
        if let Some(Err(why)) = crate::model_align_pick::solved(state) {
            let level = if d.picks.is_empty() { Level::Note } else { Level::Failed };
            out.push(IssueRow { level, cause: format!("Align {} to Z plane: cannot apply: {why}", d.model), fix: fix(), op: None, say: Default::default() });
        }
    }
    let kind = state.op_ui.params.kind();
    if let (UiTarget::Operation(n), Some(why)) = (state.pane_target(), camcraft_app::operation::area_unsupported(kind))
        && *n == state.op_ui.name
        && state.op_ui.area.has_boundary_edits()
    {
        out.push(IssueRow { level: Level::Note, cause: format!("{n}: boundary settings do not apply to it: {why}."), fix: Fix::Open(n.clone()), op: Some(n.clone()), say: Default::default() });
    }
    out
}
