//! The Issues rows of the tool library window (#6300, UI audit #6292 group
//! C): the reasons that its pages no longer print. A page shows a state
//! word (`REFUSED`, `DRAFT_REFUSED`, `WARNING`); the reason is a row here.
//! A row exists only for something that affects the document: the Tool-scope
//! refusal of a command that the user ran (#6312 rule). What a page finds
//! in a draft or a picked entry is not an issue of the document: the page
//! shows the state word, and the reasons that it posted this frame
//! (`ToolLibraryView::reasons`, cleared with each frame and with the
//! window) are the word's hover text.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::{ErrorScope, State};

/// The state word of a command that was refused: its reason is an Issues row.
pub(crate) const REFUSED: &str = "Refused - see Issues";
/// The state word of a draft or picked entry that fails a check; the reasons
/// are its hover text, and no Issues row exists until a command is refused.
pub(crate) const DRAFT_REFUSED: &str = "Refused";
/// The state word of a draft that has a warning (hover text).
pub(crate) const WARNING: &str = "Warning";

fn row(failed: bool, site: &str, text: &str) -> IssueRow {
    IssueRow {
        level: if failed { Level::Failed } else { Level::Review },
        cause: format!("Tool library: {text}"),
        fix: Fix::ToolLibrary(site.to_owned()),
        op: None,
        say: Default::default(),
    }
}

/// The rows of the Tool-scope refusal of the last command. A row exists only
/// while a surface that shows its word is open: the tool library window, the
/// tool shape window or a tool page (Properties). With none open, a refusal
/// has no word and no row.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let shown = state.tool_library.is_some()
        || state.tool_shape_editor.is_some()
        || matches!(state.pane_target(), crate::state::UiTarget::Tool(_));
    if !shown {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(msg) = state.error_for(ErrorScope::Tool) {
        out.push(row(true, "refusal", msg));
    }
    out
}

/// Draw a state word of the window: red for a refusal, the warning ink for
/// a warning. The reasons that the page posted for this kind are its hover
/// text; a command refusal is also a row of the Issues card.
pub(crate) fn word(ui: &mut egui::Ui, state: &State, failed: bool, text: &str) {
    let inks = super::super::colorvision::text_inks(ui, &state.session_prefs);
    let ink = if failed { inks.error } else { super::super::theme::current().warn_ink };
    let r = ui.colored_label(ink, text);
    if let Some(v) = state.tool_library.as_ref() {
        r.on_hover_ui(|ui| {
            for p in v.reasons.iter().filter(|p| p.failed == failed) {
                ui.label(&p.text);
            }
        });
    }
}

/// The Tool-scope refusal of the last command as a state word, where a
/// page printed it before; nothing when there is none.
pub(crate) fn refusal_word(ui: &mut egui::Ui, state: &State) {
    if state.error_for(ErrorScope::Tool).is_some() {
        word(ui, state, true, REFUSED);
    }
}
