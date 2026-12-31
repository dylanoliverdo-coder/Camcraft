//! D38 (owner, 21 Dec): the unit of a new project is a preference. A project
//! that exists keeps its own unit, which the status chip shows; no page of a
//! project edits it. The Post window's "Program units" is left as it was.
//! Provenance: our own design; no vendor material.

use egui::Ui;

use camcraft_app::units::Unit;

use super::super::layout::{Look, Seg, choice_line, kit_segments};
use crate::state::State;

/// The row's words.
pub(crate) const NEW_UNITS: &str = "Units of a new project";

/// The Settings row: millimetres or inches for each new project.
pub(crate) fn row(ui: &mut Ui, state: &mut State) {
    let mut u = if state.session_prefs.library.new_project_inch { Unit::Inches } else { Unit::Millimeters };
    choice_line(ui, true, |ui| {
        ui.label(NEW_UNITS).on_hover_text("A new project counts in this unit. A project that exists keeps its own.");
        let opts = [Seg::new(Unit::Millimeters, Unit::Millimeters.label()), Seg::new(Unit::Inches, Unit::Inches.label())];
        if kit_segments(ui, NEW_UNITS, &mut u, &opts, Look::Inline) {
            state.session_prefs.library.new_project_inch = u == Unit::Inches;
            state.persist_prefs();
        }
    });
}

/// D38: the unit is a preference of new projects, not a field of the stock.
/// Gate map: covers ui::egui_app::settings_moved (units), ui::state_first_setup.
#[cfg(test)]
mod tests {
    use camcraft_app::units::{self, Unit};

    use crate::state::{CommandKind, State};

    fn with_inch(on: bool) -> State {
        let mut state = State::new();
        state.session_prefs.library.default_machine = None;
        state.session_prefs.library.new_project_inch = on;
        state
    }

    #[test]
    fn a_new_document_takes_the_unit_of_the_preferences() {
        for (on, want) in [(false, Unit::Millimeters), (true, Unit::Inches)] {
            let mut state = with_inch(on);
            state.run(CommandKind::NewDocument);
            assert_eq!(units::of(&state.world), want);
            assert!(!state.history.can_undo() && !state.history.is_dirty(), "the start of a document is no edit");
        }
    }

    #[test]
    fn a_saved_project_keeps_its_own_unit() {
        let mut inch = with_inch(true);
        inch.run(CommandKind::NewDocument);
        let path = std::env::temp_dir().join(format!("camcraft-d38-{}.camproj", std::process::id()));
        inch.run(CommandKind::SaveProjectFile(path.clone()));
        let mut state = with_inch(false);
        state.run(CommandKind::OpenProjectFile(path.clone()));
        assert_eq!(units::of(&state.world), Unit::Inches, "{}", *state.status);
        let _ = std::fs::remove_file(path);
    }
}
