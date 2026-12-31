//! The safety state on a fold chip (#4483, the #4245 E2 rule): a folded
//! pane still says, as text with a glyph, what the user must act on. The
//! Browser chip counts the operations that need work; the Properties chip
//! names the state of the open operation in the words decided on #4245
//! (`operation_state::Word::text`); the reasons are rows of the Issues card (#6185). Both read the same live sources as
//! the tree and the operation page (`status_of`, `tool_problem_of`).
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::model;
use camcraft_ui_kit::fold::{ChipState, ChipTone};

use crate::egui_app::shell::Tab;
use crate::operation_state::{OperationState, Word};
use crate::state::{State, UiTarget};

fn chip(tone: ChipTone, text: impl Into<String>, detail: impl Into<String>) -> ChipState {
    ChipState { tone, text: text.into(), detail: detail.into() }
}

/// The Browser chip: the counts of refused, failed, stale and never-generated
/// operations of the program (a suppressed one is not in it) and the warnings of the toolpaths (#4503; a stale or blocked
/// operation counts its old warnings too, as its tree row prints them),
/// or "Up to date" when none needs work. `None` with no operation in the
/// document.
pub(crate) fn browser_state(state: &State) -> Option<ChipState> {
    let w = &state.world;
    let (mut refused, mut stale, mut never, mut review) = (0_usize, 0_usize, 0_usize, 0_usize);
    let (mut failed, mut incomplete) = (0_usize, 0_usize);
    let (mut warned, mut total, mut suppressed) = (0_usize, 0_usize, 0_usize);
    for (_, e) in model::named_entities(w) {
        if !model::is_operation(w, &e) {
            continue;
        }
        total += 1;
        // The one operation state (#5488): the tree row and the band count
        // the same warnings.
        let st = OperationState::read(state, &e);
        if st.word == Word::Suppressed {
            suppressed += 1;
            continue;
        }
        warned += st.warnings;
        match st.word {
            Word::Failed => failed += 1,
            Word::PostRefused | Word::Blocked => refused += 1,
            Word::Stale => stale += 1,
            Word::Never => never += 1,
            Word::Incomplete => incomplete += 1,
            // A "Review" word with no warning is an entry note only: the
            // row says Review, so the folded chip does too (same word).
            Word::Review if st.warnings == 0 => review += 1,
            Word::Review | Word::UpToDate | Word::Suppressed => {}
        }
    }
    if total == 0 {
        return None;
    }
    if suppressed == total {
        // No program: the post refuses the document, so this is no "all well".
        return Some(chip(ChipTone::Attention, format!("{} \u{b7} no program", Word::Suppressed.text()), "Every operation is suppressed"));
    }
    let warn_word = if warned == 1 { "warning" } else { "warnings" };
    let parts: Vec<String> = [(refused, "refused"), (failed, "failed"), (incomplete, "incomplete"), (stale, "to regenerate"), (never, "never generated"), (review, "to review"), (warned, warn_word)]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, word)| format!("{n} {word}"))
        .collect();
    Some(if parts.is_empty() {
        chip(ChipTone::Ok, Word::UpToDate.text(), "")
    } else {
        chip(ChipTone::Attention, parts.join(" \u{b7} "), "")
    })
}

/// The Properties chip: the state of the open operation. `None` when the
/// pane shows no operation.
pub(crate) fn properties_state(state: &State) -> Option<ChipState> {
    let UiTarget::Operation(name) = state.target() else { return None };
    let w = &state.world;
    let e = model::find_by_name(w, name)?;
    let st = OperationState::read(state, &e);
    let count = st.warning_count_text();
    let word = st.headline();
    // #6185, #6123: the chip is the word and the count; every reason is a row of the Issues card.
    Some(match st.word {
        Word::UpToDate | Word::Suppressed => chip(ChipTone::Ok, word, ""),
        Word::PostRefused | Word::Review if !count.is_empty() => chip(ChipTone::Attention, format!("{word} \u{b7} {count}"), ""),
        _ => chip(ChipTone::Attention, word, ""),
    })
}

/// What the header strip of a folded pane that shows `tab` names besides
/// its title (#5230, #5888): the open operation of Properties.
pub(crate) fn subject(state: &State, tab: &Tab) -> Option<String> {
    match (tab, state.target()) {
        (Tab::Properties, UiTarget::Operation(name)) => Some(name.clone()),
        _ => None,
    }
}

/// The state line on the header strip of a folded pane that shows `tab`.
pub(crate) fn of(state: &State, tab: &Tab) -> Option<ChipState> {
    match tab {
        Tab::Browser => browser_state(state),
        Tab::Properties => properties_state(state),
        _ => None,
    }
}
