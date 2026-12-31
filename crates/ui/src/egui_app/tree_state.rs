//! The state of a Browser row (#5498): a word, its weight and the hover
//! reason. The word comes from `OperationState` (#5488) in `browser_tree`;
//! the kit row shows it as the row's count text, its mark and its tooltip
//! (`browser_kit`, #5952).
//! Provenance: our own words over the one operation state.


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
    /// Out of the program (suppressed): the row is dim and has no mark.
    Out,
}

/// The state of one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowState {
    pub word: &'static str,
    pub tone: Tone,
    /// The state glyph that CamCraft paints on the row; `None` where the
    /// kit's own mark says it (a warning, a refusal).
    pub glyph: Option<super::icons::Icon>,
    /// Hover text of the whole row: the operation's kind, never a reason.
    pub hover: String,
}

/// The status glyph of the same word, for the operation page's band.
pub(crate) fn row_state_glyph(word: crate::operation_state::Word) -> super::icons::Icon {
    use super::icons::Icon;
    use crate::operation_state::Word;
    match word {
        Word::Never => Icon::BadgeNever,
        Word::Stale => Icon::BadgeStale,
        Word::UpToDate => Icon::BadgeOk,
        Word::Incomplete | Word::Review => Icon::BadgeWarning,
        Word::PostRefused | Word::Blocked => Icon::BadgeRefused,
        Word::Failed => Icon::BadgeFailed,
        Word::Suppressed => Icon::BadgeSuppressed,
    }
}

/// The weight of the same `OperationState` word.
pub(crate) fn row_tone(word: crate::operation_state::Word) -> Tone {
    use crate::operation_state::Word;
    match word {
        Word::Never | Word::UpToDate => Tone::Quiet,
        Word::Stale | Word::Incomplete | Word::Review => Tone::Warn,
        Word::PostRefused | Word::Failed | Word::Blocked => Tone::Refused,
        Word::Suppressed => Tone::Out,
    }
}

/// The state of an operation row (#5498). The kind rides the hover text.
/// The reason of a refusal does not: failure texts are told in the Issues
/// card only (owner, 7 Dec; #5887).
pub(crate) fn row_state(word: crate::operation_state::Word, kind: &str) -> RowState {
    use crate::operation_state::Word;
    let own = matches!(word, Word::Never | Word::UpToDate | Word::Stale | Word::Suppressed);
    RowState { word: word.text(), tone: row_tone(word), glyph: own.then(|| row_state_glyph(word)), hover: kind.to_owned() }
}
