//! #6443: the command search finds a few often sought fields of the OPEN
//! operation (Stepdown, Break-through) and takes the user to them. The set
//! is a static table keyed by the operation kind, so there is no index to
//! build, to keep or to leak: switching the operation switches the rows.
//! A pick opens the section and files a focus request; it never writes a
//! value. Provenance: our own design notes; no HSMWorks material involved.

use camcraft_app::operation::OpType;

use crate::egui_app::op_tabs::{SECTIONS, SEC_HEIGHTS};
use crate::state::State;

/// One searchable field of an operation kind.
pub(in crate::egui_app) struct Field {
    /// The row's label on the property page: the focus request names it.
    pub label: &'static str,
    /// The label in lower case, so a search allocates nothing to compare.
    pub name: &'static str,
    /// Lower case words that find it besides the label.
    pub words: &'static str,
    pub kinds: &'static [OpType],
    pub section: usize,
}

/// Only fields that the page draws on the named section for the named kinds
/// (a test draws each page and looks for the row).
pub(in crate::egui_app) const FIELDS: &[Field] = &[
    Field { label: "Stepdown", name: "stepdown", words: "step down depth per pass heights", kinds: &[OpType::Face, OpType::Pocket], section: SEC_HEIGHTS },
    Field { label: "Break-through", name: "break-through", words: "breakthrough through hole heights", kinds: &[OpType::Drill, OpType::Bore, OpType::Thread], section: SEC_HEIGHTS },
];

/// A result: the row to focus and the section that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) struct FieldRef {
    pub label: &'static str,
    pub section: usize,
}

impl FieldRef {
    /// "Operation › Section": where the field stands.
    pub fn path(self) -> String {
        format!("Operation › {}", SECTIONS.get(self.section).copied().unwrap_or("Heights"))
    }
}

/// The fields of the open operation that the lower case `query` finds.
/// None when no operation is open; the rows of any other kind are never
/// listed.
pub(super) fn find(state: &State, query: &str) -> (Option<OpType>, Vec<FieldRef>) {
    if !matches!(state.pane_target(), crate::state::UiTarget::Operation(_)) {
        return (None, Vec::new());
    }
    let kind = state.op_ui.params.kind();
    let hits = FIELDS
        .iter()
        .filter(|f| f.kinds.contains(&kind))
        .filter(|f| query.split_whitespace().all(|w| f.name.contains(w) || f.words.contains(w)))
        .map(|f| FieldRef { label: f.label, section: f.section })
        .collect();
    (Some(kind), hits)
}

/// Open the section that holds the field. View state only: no command,
/// no value. The caller also files the focus request (`request`).
pub(in crate::egui_app) fn open_section(state: &mut State, f: FieldRef) {
    state.op_tab = f.section;
    // Also when the user folded the group that was revealed last.
    state.op_groups.reveal(state.op_ui.params.kind(), f.section);
}

/// Ask the property page to focus the row; it does so when it draws it.
pub(in crate::egui_app) fn request(ctx: &egui::Context, f: FieldRef) {
    crate::egui_app::layout::field_find::request(ctx, f.label);
}
