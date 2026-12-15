//! The state of a Browser row (#5498): a word, its weight and the hover
//! reason. The word comes from `OperationState` (#5488) in `browser_tree`;
//! the kit row shows it as the row's count text, its mark and its tooltip
//! (`browser_kit`, #5952).
//! Provenance: our own words over the one operation state.

use crate::state::State;

/// How much the state weighs. The word carries the meaning, so the mark is
/// never the only cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Nothing to act on: never generated, or current.
    Quiet,
    /// Look at it: stale, to review, no machine.
    Warn,
    /// The path is refused: failed, blocked, post refused.
    Refused,
}

/// The state of one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowState {
    pub word: &'static str,
    pub tone: Tone,
    /// Hover text of the whole row: the operation's kind, never a reason.
    pub hover: String,
}

/// The state word of the Browser row, read from the one `OperationState`
/// word (#5488): no second rule for what a row says.
pub(crate) fn row_tag(word: crate::operation_state::Word) -> &'static str {
    use crate::operation_state::Word;
    match word {
        Word::Never => "never",
        Word::Stale => "stale",
        Word::PostRefused => "refused",
        Word::Failed => "failed",
        Word::Incomplete => "incomplete",
        Word::Review => "review",
        Word::UpToDate => "current",
        Word::Blocked => "blocked",
    }
}

/// The status glyph of the same word, for the operation page's band.
pub(crate) fn row_state_glyph(word: crate::operation_state::Word) -> super::icons::Icon {
    use super::icons::Icon;
    use crate::operation_state::Word;
    match word {
        Word::Never => Icon::BadgeNever,
        Word::Stale => Icon::BadgeStale,
        Word::UpToDate => Icon::BadgeOk,
        Word::PostRefused | Word::Failed | Word::Incomplete | Word::Review | Word::Blocked => Icon::BadgeWarning,
    }
}

/// The weight of the same `OperationState` word.
pub(crate) fn row_tone(word: crate::operation_state::Word) -> Tone {
    use crate::operation_state::Word;
    match word {
        Word::Never | Word::UpToDate => Tone::Quiet,
        Word::Stale | Word::Incomplete | Word::Review => Tone::Warn,
        Word::PostRefused | Word::Failed | Word::Blocked => Tone::Refused,
    }
}

/// The state of an operation row (#5498). The kind rides the hover text.
/// The reason of a refusal does not: failure texts are told in the Issues
/// card only (owner, 7 Dec; #5887).
pub(crate) fn row_state(word: crate::operation_state::Word, kind: &str) -> RowState {
    RowState { word: row_tag(word), tone: row_tone(word), hover: kind.to_owned() }
}

/// The setup hint at the foot of the Browser (revD, #5498): shown while the
/// program has no operation yet.
pub(crate) const SETUP_HINT: &str = "Setup first: machine, stock and work zero, then the operations in program order.";

/// True while the hint stands: no operation in the program.
pub(crate) fn setup_hint_shown(state: &State) -> bool {
    camcraft_app::program_entry::sequence(&state.world).is_empty()
}
