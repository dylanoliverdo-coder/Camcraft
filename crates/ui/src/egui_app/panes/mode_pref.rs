//! The machine type button of the ribbon (flow v2 4.2a, D32): always at the
//! left of the ribbon, naming the machine kind of the active setup. Its
//! list changes that setup's machine through the same command and question
//! as before. #9760: it was a preference (off by default) from 0.34.0; users
//! did not find how to turn to Turning or Wire EDM, so the preference is
//! gone. A stored `showMachineType` key is read and ignored.
//! Provenance: our own design notes (flow v2 4.2a); no outside source.

use crate::state::State;

/// The caption of the button for the active setup's machine kind.
pub(super) fn caption(state: &State) -> &'static str {
    let current = camcraft_app::machine::kind_of(&state.world);
    camcraft_app::machine_modes::mode_row(current).map_or("Machine", |(_, c, _)| c)
}

/// Gate map: covers ui::egui_app::panes::mode_pref.
#[cfg(test)]
mod tests {
    use super::caption;
    use crate::state::State;

    #[test]
    fn the_machine_type_button_names_the_active_kind() {
        assert_eq!(caption(&State::new()), "Milling");
    }
}
