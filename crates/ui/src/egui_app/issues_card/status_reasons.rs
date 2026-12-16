//! The Issues rows of failed actions (#6300 slice A, UI audit #6292 group
//! A): open, save, export, import, drop, panel setup, ribbon, MCP, CLI link
//! and the warning of a post that wrote its file. The status line shows
//! only a state word; the reason is one row for each area, read at draw time
//! from `State::issues_view.reasons`. The row has a Dismiss fix.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The rows of the failed actions that stand, in the order of the areas.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    state
        .issues_view.reasons
        .iter()
        .map(|(area, reason)| {
            let (level, text) = if area == "Post warning" {
                (Level::Review, format!("Post wrote its file with a warning: {}.", reason.trim_end_matches('.')))
            } else {
                (Level::Failed, format!("{area}: {}.", reason.trim_end_matches('.')))
            };
            IssueRow { level, cause: text, fix: Fix::Dismiss(area.to_owned()), op: None }
        })
        .collect()
}
