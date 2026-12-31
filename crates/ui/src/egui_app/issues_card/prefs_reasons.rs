//! The Issues row of a failed preferences write (#6303, UI audit #6292):
//! the pick and the Settings window name the refusal on the status line;
//! the reason stands here as one failed row until a write lands. It reads
//! the one State field the write paths set (`prefs_save_failure`), so
//! nothing grows and nothing outlives the failure.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The rows for the last preferences write that failed, if one stands.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let Some(why) = state.prefs_save_failure.as_deref() else {
        return Vec::new();
    };
    vec![IssueRow {
        level: Level::Failed,
        cause: format!("Preferences not saved: {}. The next save tries again.", why.trim_end_matches('.')),
        fix: Fix::OpenSettings,
        op: None,
        say: Default::default(),
    }]
}