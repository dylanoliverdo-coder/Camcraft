//! Esc on the operation page (`op_draft`, D34): the field that is typed, then
//! the edits, then the page. The footer says which one the next Esc is. Edits
//! that were dropped come back with Undo.
//! Provenance: our own page law; no vendor material.

use crate::state::{OpUi, State, UiTarget};

use super::{count, op_of};

/// Edits that Esc or "Discard edits" dropped: the next Undo brings them back,
/// while nothing else was done after it.
#[derive(Clone, Debug)]
pub(crate) struct Discarded {
    pub(super) draft: OpUi,
    pub(super) history: (u64, Option<u64>, usize),
}

/// What the next Esc does on the operation page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NextEsc {
    /// Something over the page takes it.
    Above(&'static str),
    /// A text field has the keys: Esc takes back what is typed in it.
    Field,
    /// A pick of the page collects clicks in the view: Esc stops it.
    Pick,
    /// Esc drops the edits and stays.
    Edits,
    /// Esc closes the page.
    Close,
}

impl State {
    /// Drop the edits of the open page and stay on it. Undo brings them back.
    pub(crate) fn discard_page_edits(&mut self) {
        let name = self.op_ui.name.clone();
        let n = self.page_edits().len();
        let (Some(op), true) = (op_of(self, &name), self.has_page_edits()) else { return };
        self.op_page.discarded = Some(Discarded { draft: self.op_ui.clone(), history: self.history_stamp() });
        self.op_ui.base = None;
        self.mirror_operation(&name, &op);
        self.op_page.mark = None;
        self.op_page.refusals_dropped = true;
        self.retire_stale_feedback();
        *self.status = format!("{}: {} discarded - Undo brings {} back", self.op_label(&name), count(n.max(1)), if n > 1 { "them" } else { "it" });
    }

    /// Whether the next Undo brings discarded edits back.
    /// Not while a page holds edits: Undo is the document's then.
    pub(crate) fn can_undo_discard(&self) -> bool {
        // Edits made after the discard are the user's newer word.
        !self.has_page_edits() && self.op_page.discarded.as_ref().is_some_and(|d| d.history == self.history_stamp() && op_of(self, &d.draft.name).is_some())
    }

    /// Undo of a discard: the edits are on their page again. `true` when it
    /// did; the document is not touched then.
    pub(crate) fn undo_discard(&mut self) -> bool {
        let possible = self.can_undo_discard();
        let Some(Discarded { draft, .. }) = self.op_page.discarded.take().filter(|_| possible) else { return false };
        // The page that is open now can have edits of its own.
        if self.op_ui.name != draft.name && !self.flush_open_page("undo") {
            return true;
        }
        let name = draft.name.clone();
        self.op_ui = draft;
        self.land_on(UiTarget::Operation(name.clone()));
        self.op_synced = (String::new(), self.doc_version);
        self.sync_ops_ui();
        let n = self.page_edits().len().max(1);
        *self.status = format!("undo: {} of {} {} back on the page", count(n), self.op_label(&name), if n == 1 { "is" } else { "are" });
        true
    }

    /// What the next Esc does while an operation page is open.
    pub(crate) fn next_esc(&self) -> NextEsc {
        if let Some(what) = self.op_page.esc_above {
            NextEsc::Above(what)
        } else if self.op_page.typing {
            NextEsc::Field
        } else if self.page_pick_armed() {
            NextEsc::Pick
        } else if self.has_page_edits() {
            NextEsc::Edits
        } else {
            NextEsc::Close
        }
    }

    fn page_pick_armed(&self) -> bool {
        self.op_ui.start_exit_pick.is_some() || self.op_ui.picks != Default::default() || self.boundary_pick.is_some()
    }

    /// The Esc key on the open operation page, when nothing above the page
    /// took it.
    /// `next` is what the footer said.
    pub(crate) fn page_esc(&mut self, next: NextEsc) {
        let UiTarget::Operation(name) = self.pane_target() else { return };
        match next {
            // It took the key itself.
            NextEsc::Above(_) | NextEsc::Field => {}
            NextEsc::Pick => {
                crate::start_exit_pick::disarm(self);
                crate::hole_pick::disarm(self);
                self.op_ui.picks = Default::default();
                self.boundary_pick = None;
                *self.status = "Stopped picking".into();
            }
            NextEsc::Edits => self.discard_page_edits(),
            NextEsc::Close => self.close_operation_editor(&name),
        }
    }

    /// The quiet line beside the page's buttons (D34): only when there is
    /// something to say, an edit, a field or a pick; a page with nothing
    /// pending says nothing (the walk of 22 Dec: "Esc closes this page" read
    /// as developer text).
    pub(crate) fn esc_footer(&self) -> Option<String> {
        let quiet = !self.has_page_edits() && matches!(self.next_esc(), NextEsc::Close | NextEsc::Above(_));
        (!quiet).then(|| self.esc_line())
    }

    /// The line in the footer of the page: what is not applied, and what the
    /// next Esc does.
    pub(crate) fn esc_line(&self) -> String {
        let n = self.page_edits().len();
        let edits = if self.has_page_edits() { format!("{} not applied \u{b7} ", count(n.max(1))) } else { String::new() };
        match self.next_esc() {
            NextEsc::Above(what) => format!("{edits}Esc {what}"),
            NextEsc::Field => format!("{edits}Esc takes back this field"),
            NextEsc::Pick => format!("{edits}Esc stops picking"),
            NextEsc::Edits => format!("{edits}Esc discards {}", if n > 1 { "them" } else { "it" }),
            NextEsc::Close => "Esc closes this page".to_owned(),
        }
    }
}
