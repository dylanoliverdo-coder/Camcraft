//! The Issues card's view state (#5887): which operation's row the card
//! shows as the one to read, and the one-shot ask to reveal it. A failed
//! generation asks for the reveal, and so does a click on the "failed" word
//! of a Browser row; the dock opens the card on its next pass. View state:
//! immediate-mode, never a command, never in the project file.
//! Provenance: our own code; no HSMWorks material involved.

/// The reveal ask and the selected row of the Issues card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IssuesView {
    /// An operation whose row the card must open at. Taken by the dock.
    pub reveal: Option<String>,
    /// The operation whose row the card marks.
    pub selected: Option<String>,
    /// The marked row is scrolled into view once, on the next draw.
    pub scroll: bool,
    /// #6300 slice A: the reasons of failed actions; their rows are the card's.
    pub reasons: crate::status_reasons::StatusReasons,
}

impl IssuesView {
    /// Ask for the card to open at `operation`'s row.
    pub fn ask(&mut self, operation: &str) {
        self.reveal = Some(operation.to_owned());
    }

    /// The dock opened the card: mark the row and scroll to it once.
    pub fn arrive(&mut self, operation: String) {
        self.selected = Some(operation);
        self.scroll = true;
    }
}

/// A refused generation that stands on the operation (the stored `Failed`
/// state) is told by the Issues card, once: the card opens at its row and
/// the bar says no more than where to look. A failure that was not stored
/// (the inputs moved while it ran) has no row, so the bar keeps its text.
pub(crate) fn tell_in_issues(state: &mut crate::state::State, name: &str) {
    use crate::operation_state::{OperationState, Word};
    let stands = camcraft_app::model::find_by_name(&state.world, name)
        .is_some_and(|e| OperationState::of(&state.world, &e).word == Word::Failed);
    if stands {
        *state.status = format!("generation of {name} failed - see Issues");
        state.issues_view.ask(name);
    }
}
