//! The ribbon's workflow tabs (#5500, UI revD slice 7b): Setup, the
//! operation sections of the machine mode, Simulate and Post, in program
//! order. The chosen tab is view state: not undoable, not saved.
//! Provenance: our own design notes and the revD mockups of 2026-11-29;
//! no HSMWorks material involved.

use camcraft_app::machine::Kind;
use camcraft_app::operation::{self, OpType, Section};

/// One workflow tab of the ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkTab {
    /// The document, the setup and the history.
    Setup,
    /// One catalog section of the machine mode (2D, 3D, Drill, Turn ...).
    Ops(Section),
    /// The simulation and the stock checks.
    Simulate,
    /// The posted program.
    Post,
}

impl WorkTab {
    /// The tab's word on the ribbon.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            WorkTab::Setup => "Setup",
            WorkTab::Ops(s) => section_word(s),
            WorkTab::Simulate => "Simulate",
            WorkTab::Post => "Post",
        }
    }

    /// The tab's stable id (handles, AccessKit and test lookups).
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            WorkTab::Setup => "setup",
            WorkTab::Ops(Section::Mill2D) => "2d",
            WorkTab::Ops(Section::Mill3D) => "3d",
            WorkTab::Ops(Section::Drilling) => "drill",
            WorkTab::Ops(Section::Probing) => "probe",
            WorkTab::Ops(Section::MultiAxis) => "multi-axis",
            WorkTab::Ops(Section::Turning) => "turn",
            WorkTab::Ops(Section::Plasma) => "plasma",
            WorkTab::Ops(Section::WireEdm) => "wire-edm",
            WorkTab::Ops(Section::Sinker) => "sinker",
            WorkTab::Ops(Section::Waterjet) => "waterjet",
            WorkTab::Ops(Section::Laser) => "laser",
            WorkTab::Simulate => "simulate",
            WorkTab::Post => "post",
        }
    }
}

/// The short tab word of a catalog section (revD: 2D, 3D, Drill,
/// Multi-axis). The section's full name stays in the tips.
#[must_use]
pub fn section_word(s: Section) -> &'static str {
    match s {
        Section::Mill2D => "2D",
        Section::Mill3D => "3D",
        Section::Drilling => "Drill",
        Section::Probing => "Probe",
        Section::Turning => "Turn",
        other => other.label(),
    }
}

/// The tabs of a machine mode in program order: Setup, each catalog
/// section that the machine can run (catalog order, `shown_for`), then
/// Simulate and Post.
#[must_use]
pub fn tabs_for(machine: Kind) -> Vec<WorkTab> {
    let mut tabs = vec![WorkTab::Setup];
    tabs.extend(operation::shown_for(machine).into_iter().map(WorkTab::Ops));
    tabs.push(WorkTab::Simulate);
    tabs.push(WorkTab::Post);
    tabs
}

/// The tab that holds an operation kind: its catalog section's tab.
#[must_use]
pub fn tab_of(kind: OpType) -> WorkTab {
    WorkTab::Ops(kind.info().section)
}

/// The ribbon's view state.
#[derive(Clone, Debug, Default)]
pub struct RibbonView {
    /// The chosen tab; `None` (or a tab that the machine mode does not
    /// show) reads as Setup, the first tab.
    pub tab: Option<WorkTab>,
    /// The open operation that the ribbon saw last; `None` before the
    /// first frame.
    pub followed_op: Option<String>,
    /// The machine-mode list under the mode button is open.
    pub mode_open: bool,
    /// #5499: the ribbon is folded to its tab row. View state: kept in
    /// the user's view preferences, not undoable, not saved in the document.
    pub folded: bool,
    /// #5499: the command search field's text.
    pub search: String,
    /// #5499: the command search field is open (it has, or is about to
    /// get, the keyboard focus).
    pub search_open: bool,
    /// #5499: the search field takes the keyboard focus on its next draw.
    pub search_focus: bool,
    /// #5499: the highlighted result row of the search.
    pub search_sel: usize,
    /// The overflow list (the "»" door) of the tabs that do not fit the
    /// tab row is open.
    pub tabs_open: bool,
}

impl RibbonView {
    /// The tab that the ribbon shows for `machine`.
    #[must_use]
    pub fn active(&self, machine: Kind) -> WorkTab {
        let tabs = tabs_for(machine);
        self.tab.filter(|t| tabs.contains(t)).unwrap_or(WorkTab::Setup)
    }

    /// #5499: open the command search with the keyboard focus in it.
    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_focus = true;
    }

    /// #5499: close the command search and clear its text (Esc, or a
    /// command ran).
    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_focus = false;
        self.search.clear();
        self.search_sel = 0;
    }

    /// Opening an operation selects the tab of its family: when the open
    /// operation `op` changes to a named one, the ribbon shows the tab of
    /// its `kind`. A tab that the user picks later stays until the next
    /// operation opens. The operation that is open when the ribbon first
    /// draws (a restored selection) is not an opening: the ribbon starts
    /// on Setup, the first step of the program order.
    pub fn follow(&mut self, op: &str, kind: OpType) {
        let first = self.followed_op.is_none();
        if self.followed_op.as_deref() == Some(op) {
            return;
        }
        self.followed_op = Some(op.to_owned());
        if !first && !op.is_empty() {
            self.tab = Some(tab_of(kind));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine_modes::MACHINE_MODES;

    #[test]
    fn milling_shows_the_revd_tabs_in_program_order() {
        let labels: Vec<&str> = tabs_for(Kind::Mill).into_iter().map(WorkTab::label).collect();
        assert_eq!(labels, ["Setup", "2D", "3D", "Drill", "Probe", "Multi-axis", "Simulate", "Post"]);
    }

    #[test]
    fn every_mode_runs_setup_then_its_sections_then_simulate_and_post() {
        for (kind, caption, _) in MACHINE_MODES {
            let tabs = tabs_for(kind);
            assert_eq!(tabs.first(), Some(&WorkTab::Setup), "{caption}");
            assert_eq!(tabs[tabs.len() - 2..], [WorkTab::Simulate, WorkTab::Post], "{caption}");
            let sections: Vec<WorkTab> = operation::shown_for(kind).into_iter().map(WorkTab::Ops).collect();
            assert!(!sections.is_empty(), "{caption}: a mode has at least one operation tab");
            assert_eq!(tabs[1..tabs.len() - 2], sections[..], "{caption}: the operation tabs in catalog order");
            let mut ids: Vec<&str> = tabs.iter().map(|t| t.id()).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), tabs.len(), "{caption}: tab ids are unique");
        }
        let turn: Vec<&str> = tabs_for(Kind::Lathe).into_iter().map(WorkTab::label).collect();
        assert!(turn.contains(&"Turn"), "the lathe has its Turn tab: {turn:?}");
    }

    #[test]
    fn opening_a_drill_operation_selects_the_drill_tab() {
        let mut view = RibbonView::default();
        assert_eq!(view.active(Kind::Mill), WorkTab::Setup, "a fresh ribbon shows Setup");
        // The operation open at the first frame is a restored selection.
        view.follow("Contour1", OpType::Contour);
        assert_eq!(view.active(Kind::Mill), WorkTab::Setup, "the first frame keeps Setup");
        view.follow("Drill1", OpType::Drill);
        assert_eq!(view.active(Kind::Mill), WorkTab::Ops(Section::Drilling));
        assert_eq!(view.active(Kind::Mill).label(), "Drill");
        // A tab the user picks stays while the same operation is open.
        view.tab = Some(WorkTab::Simulate);
        view.follow("Drill1", OpType::Drill);
        assert_eq!(view.active(Kind::Mill), WorkTab::Simulate);
        // Closing the page keeps the tab; the next operation selects its own.
        view.follow("", OpType::Drill);
        assert_eq!(view.active(Kind::Mill), WorkTab::Simulate);
        view.follow("Pocket1", OpType::Pocket);
        assert_eq!(view.active(Kind::Mill), WorkTab::Ops(Section::Mill2D));
    }

    #[test]
    fn a_tab_that_the_mode_does_not_show_reads_as_setup() {
        let view = RibbonView { tab: Some(WorkTab::Ops(Section::Turning)), ..RibbonView::default() };
        assert_eq!(view.active(Kind::Mill), WorkTab::Setup);
        assert_eq!(view.active(Kind::Lathe), WorkTab::Ops(Section::Turning));
    }
}
