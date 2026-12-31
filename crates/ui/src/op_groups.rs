//! Which fold groups of the operation page are open (#5502, plan B): the
//! Contour page draws its sections as fold groups in one scrolling column
//! in place of the tab bar. The fold bits are view state, like the tab
//! (`State::op_tab`): never a command, never saved. `op_tab` keeps its
//! meaning, "the section revealed last": code that sets it to reveal a
//! section opens that section's group on the next frame (`sync_tab`).
//!
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::operation::OpType;

use crate::state::State;

/// The section index of the Geometry group (`op_tabs::SEC_GEO`).
const GEO: usize = 0;

/// Whether `kind` draws the plan-B page (fold groups, status band, action
/// band of three): the kinds of the page's table. Every other kind keeps the
/// tab bar until its page family follows.
#[must_use]
pub fn plan_b(kind: OpType) -> bool {
    crate::egui_app::op_page::table::page_of(kind).is_some()
}

/// The open fold groups of each plan-B kind, and the section that the
/// page last synced from `op_tab`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpGroups {
    open: Vec<(OpType, usize)>,
    seen: Option<(OpType, usize)>,
    /// The group that stays open after a fold to fit: the page scrolls to it once.
    reveal: Option<(OpType, usize)>,
}

impl Default for OpGroups {
    /// Geometry is open on first show: viewport picking is locked while it is
    /// folded, and picking is the first step.
    fn default() -> Self {
        Self { open: crate::egui_app::op_page::table::PAGES.iter().map(|p| (p.kind, GEO)).collect(), seen: None, reveal: None }
    }
}

impl OpGroups {
    /// Whether the group `sec` of `kind` is open.
    #[must_use]
    pub fn is_open(&self, kind: OpType, sec: usize) -> bool {
        self.open.contains(&(kind, sec))
    }

    /// Open or fold the group `sec` of `kind`.
    pub fn set_open(&mut self, kind: OpType, sec: usize, open: bool) {
        let key = (kind, sec);
        match (open, self.open.contains(&key)) {
            (true, false) => self.open.push(key),
            (false, true) => self.open.retain(|k| *k != key),
            _ => {}
        }
    }

    /// Follow `op_tab`: when `tab` differs from the section synced last for
    /// `kind`, open its group, remember it and return it (the page scrolls
    /// that header into view). `None` when nothing changed.
    pub fn sync_tab(&mut self, kind: OpType, tab: usize) -> Option<usize> {
        if self.seen == Some((kind, tab)) {
            return None;
        }
        self.set_open(kind, tab, true);
        self.seen = Some((kind, tab));
        Some(tab)
    }

    /// Open the group `sec` of `kind`, and scroll the page to it once.
    pub fn reveal(&mut self, kind: OpType, sec: usize) {
        self.set_open(kind, sec, true);
        self.reveal = Some((kind, sec));
    }

    /// Remember `tab` as synced for `kind` without a scroll (a header click
    /// opened it).
    pub fn mark_seen(&mut self, kind: OpType, tab: usize) {
        self.seen = Some((kind, tab));
    }

    /// Open only the group `sec` of `kind` (tests, and a reader that needs
    /// exactly one section on screen).
    pub fn show_only(&mut self, kind: OpType, sec: usize) {
        self.open.retain(|(k, _)| *k != kind);
        self.open.push((kind, sec));
        self.seen = Some((kind, sec));
    }

    /// Open the group `sec` of `kind` and fold the others, but not one of `keep`.
    pub fn show_and_keep(&mut self, kind: OpType, sec: usize, keep: &[usize]) {
        self.open.retain(|(k, s)| *k != kind || keep.contains(s));
        self.set_open(kind, sec, true);
        self.seen = Some((kind, sec));
    }

    /// A page that does not fit: fold each group of `kind` that was opened
    /// before the last one. `keep` holds the focus and stays, and so does
    /// Geometry: while it is folded a click in the view picks nothing. Gives
    /// whether a group folded.
    pub fn fold_to_last(&mut self, kind: OpType, keep: Option<usize>) -> bool {
        let Some(last) = self.open.iter().rev().find(|(k, _)| *k == kind).map(|(_, s)| *s) else { return false };
        let before = self.open.len();
        self.open.retain(|(k, s)| *k != kind || *s == last || *s == GEO || Some(*s) == keep);
        let folded = self.open.len() < before;
        if folded {
            self.reveal = Some((kind, last));
        }
        folded
    }

    /// Whether the page has to scroll to the group `sec` of `kind`, once.
    pub fn take_reveal(&mut self, kind: OpType, sec: usize) -> bool {
        self.reveal.take_if(|r| *r == (kind, sec)).is_some()
    }

    /// Fold every group of `kind`, and mark `tab` synced so that the next
    /// frame does not open it again.
    pub fn fold_all(&mut self, kind: OpType, tab: usize) {
        self.open.retain(|(k, _)| *k != kind);
        self.seen = Some((kind, tab));
    }
}

impl State {
    /// Whether the section `sec` of the edited operation is on screen: its
    /// fold group is open on a plan-B page, else it is the open tab.
    #[must_use]
    pub fn section_shown(&self, sec: usize) -> bool {
        let kind = self.op_ui.params.kind();
        if plan_b(kind) { self.op_groups.is_open(kind, sec) } else { self.op_tab == sec }
    }

    /// Open the group with the field that a refusal names. A group with an edit
    /// that is not applied stays open.
    pub(crate) fn show_refused(&mut self, sec: usize) {
        let edited: Vec<usize> = self.page_edits().iter().filter_map(|m| m.section).collect();
        self.op_tab = sec;
        self.op_groups.show_and_keep(self.op_ui.params.kind(), sec, &edited);
    }
}

#[cfg(test)]
#[path = "op_groups_tests.rs"]
mod tests;
