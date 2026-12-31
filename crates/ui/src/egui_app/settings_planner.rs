//! #7382: the "DEBUGGING V2 PATHS" row of the Tools and import page. Off
//! (the default) the old planners (v1) plan the phase-1 kinds; on, the
//! path kernel (v2) does, and a kind that v2 does not plan yet is refused
//! by name - never planned by v1 in silence. The choice is per user
//! (`prefs.json`), never the project's, and takes effect at the next
//! generate (`camcraft_app::operation::planner_choice`). While
//! `CAMCRAFT_PLANNER` is set, the variable decides: the row shows its
//! state, disabled, and says so.
//! Provenance: our own row, written from issue #7382; our own wording.

use camcraft_app::operation::planner_choice;
use egui::Ui;

use crate::state::State;

/// The exact label of the row (#7382).
pub(crate) const DEBUG_V2_PATHS: &str = planner_choice::DEBUG_V2_PATHS;

/// The row: a checkbox, or the variable's state while it overrides.
pub(crate) fn row(ui: &mut Ui, state: &mut State) {
    let help = "On: the path kernel (v2) plans the 2D kinds and 3D Pocket. A kind that v2 does not plan yet is refused by name. Off: the old planners (v1).";
    match planner_choice::override_shown(planner_choice::planner_env_override()) {
        Some((on, why)) => {
            let mut on = on;
            ui.add_enabled_ui(false, |ui| solidcraft_ui_kit::checkbox(ui, DEBUG_V2_PATHS, &mut on))
                .response
                .on_disabled_hover_text(why.as_str());
            ui.label(why);
        }
        None => {
            let mut on = state.debug_v2_paths;
            if solidcraft_ui_kit::checkbox(ui, DEBUG_V2_PATHS, &mut on).on_hover_text(help).changed() {
                set_debug_v2_paths(state, on);
            }
        }
    }
}

/// Keep the choice (`prefs.json`) and put it on the world at once.
pub(crate) fn set_debug_v2_paths(state: &mut State, on: bool) {
    if state.debug_v2_paths != on {
        state.debug_v2_paths = on;
        state.sync_planner_choice();
        state.persist_prefs();
    }
}
