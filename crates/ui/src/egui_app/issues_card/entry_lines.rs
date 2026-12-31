//! The entry lines of an operation's Review row (#8033): after the lead, the
//! entry status lines the operation page's banner shows, whether or not
//! the operation also carries a verify warning, so the Issues row names the
//! same level (a dive down a wall) in both cases.
//! Provenance: our own code; no HSMWorks material involved.

use flecs_ecs::prelude::Entity;

use super::rows::{Fix, IssueRow, Level, Say};
use crate::operation_state::{OperationState, Word};

/// The row of an operation that reads Review: a warning count in the lead
/// when there are verify warnings, entry notes when there are none.
pub(super) fn review_row(state: &crate::state::State, e: &Entity, name: String, st: &OperationState) -> IssueRow {
    let (level, lead) = if st.warnings > 0 {
        (Level::Review, format!("{name} has {} to review.{}", st.warning_count_text(), crate::operation_state::chip_tail(state, e)))
    } else {
        (Level::Note, format!("{name} has entry notes to review."))
    };
    let (lines, _) = crate::path_notes::of(&state.world, e);
    // Without a finding the first note is the title: "entry notes to review"
    // told nobody that the rings run at another feed.
    let title = match lines.first().filter(|_| st.warnings == 0) {
        Some(first) => format!("{name}: {}.", crate::path_notes::plain(first)),
        None => lead.clone(),
    };
    let more = lines.len().saturating_sub(1);
    let facts = match more {
        _ if st.warnings > 0 => String::new(),
        0 => String::new(),
        1 => "1 more note".to_owned(),
        n => format!("{n} more notes"),
    };
    let say = Say::state(st.word, title, facts);
    let cause = lines.iter().fold(lead, |s, l| format!("{s}\n{l}"));
    IssueRow { level, cause, fix: Fix::Open(name.clone()), op: Some(name), say }
}

/// The quiet row of an operation that needs nothing, for the notes of its path:
/// it stands in the list, below the others, and counts nowhere;
/// `None` without one, and for a path that is out of the program.
pub(super) fn notes_row(state: &crate::state::State, e: &Entity, name: &str, notes: &[String]) -> Option<IssueRow> {
    let word = OperationState::read(state, e).word;
    if notes.is_empty() || word != Word::UpToDate {
        return None;
    }
    let title = match notes.len() {
        1 => format!("{name}: 1 note on its path."),
        n => format!("{name}: {n} notes on its path."),
    };
    let cause = notes.iter().fold(title.clone(), |s, l| format!("{s}\n{l}"));
    Some(IssueRow { level: Level::Note, cause, fix: Fix::Open(name.to_owned()), op: Some(name.to_owned()), say: Say { quiet: true, ..Say::state(word, title, String::new()) } })
}
