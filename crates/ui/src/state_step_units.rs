//! The length unit of a STEP file that states none (#1874). The import is
//! refused (`ImportError::StepUnitsMissing`); the window then asks for the
//! unit (`egui_app::step_units_prompt`) and runs the same import again in
//! the chosen unit. A cancel imports nothing. The question is view state:
//! no document change and no history entry until the import lands, and
//! that import is the one undoable command.
//! Provenance: our own wiring over our own `ImportModel::within_in`; no
//! HSMWorks material consulted.

use std::path::{Path, PathBuf};

use camcraft_app::units::Unit;

use super::{State, file_label};

/// A STEP import that waits for its length unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepUnitsAsk {
    /// The file that states no length unit.
    pub path: PathBuf,
    /// The import-as-fixture binding of the refused import, kept for the
    /// import that runs again.
    pub as_fixture: Option<Option<String>>,
}

impl State {
    /// Ask for the length unit of `path` (the import was refused for it).
    pub(super) fn ask_step_units(&mut self, path: PathBuf, as_fixture: Option<Option<String>>) {
        // #3659: a second file never replaces the question of the first; the
        // same file asks once (by path).
        let known = self.step_units_ask.iter().chain(self.step_units_waiting.iter()).any(|a| a.path == path);
        if known {
            return;
        }
        *self.status = format!("{} states no length unit - choose the unit it was drawn in", file_label(&path));
        let ask = StepUnitsAsk { path, as_fixture };
        if self.step_units_ask.is_none() {
            self.step_units_ask = Some(ask);
        } else {
            self.step_units_waiting.push_back(ask);
        }
    }

    /// Show the next waiting question when none is on screen. Called when an
    /// import has landed (or the previous question was cancelled), never while
    /// a re-import runs: the fixture binding of the next file must not reach
    /// the import in flight (#3659, #3166 review).
    pub(super) fn promote_step_units_question(&mut self) {
        if self.step_units_ask.is_none() {
            self.step_units_ask = self.step_units_waiting.pop_front();
        }
    }

    /// The answer to the question: import the file again in `unit`, or,
    /// with `None`, import nothing. Without a question it does nothing.
    pub(crate) fn resolve_step_units(&mut self, unit: Option<Unit>) {
        let Some(ask) = self.step_units_ask.take() else { return };
        let Some(unit) = unit else {
            *self.status = format!("import of {} cancelled: the file states no length unit", file_label(&ask.path));
            self.promote_step_units_question();
            return;
        };
        self.import_as_fixture = ask.as_fixture;
        self.step_units_next = Some((ask.path.clone(), unit));
        self.import_path(ask.path);
    }

    /// The unit chosen for the import of `path`, taken once. Every import
    /// start clears the choice: a unit chosen for one import never waits
    /// for a later import of the same file (#3166 review).
    pub(super) fn take_step_units(&mut self, path: &Path) -> Option<Unit> {
        self.step_units_next.take().and_then(|(p, unit)| (p == path).then_some(unit))
    }
}

#[cfg(test)]
mod worker_lost_tests {
    use super::*;
    use crate::state::StepUnitsAsk;

    /// #5958 review: when the import worker dies, the waiting unit question
    /// is shown, not stranded.
    #[test]
    fn a_lost_import_worker_promotes_the_waiting_question() {
        let mut state = State::new();
        state.step_units_waiting.push_back(StepUnitsAsk { path: PathBuf::from("waiting.step"), as_fixture: None });
        let (tx, rx) = std::sync::mpsc::channel();
        drop(tx);
        state.import.rx = Some(rx);
        state.poll_import();
        assert_eq!(*state.status, "import failed - see Issues");
        assert!(state.import_failure.as_ref().is_some_and(|f| f.cause().contains("worker")), "the reason is the Issues row");
        assert_eq!(state.step_units_ask.as_ref().map(|a| a.path.clone()), Some(PathBuf::from("waiting.step")));
    }
}
