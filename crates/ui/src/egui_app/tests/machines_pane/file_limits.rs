//! #9770: a machine file that comes by its path (the file dialog and a
//! dropped file end in the same mount) is refused when a stated spindle
//! limit is not a number. The user reads the file and the field.
//! Provenance: our own tests; no vendor material.
//! Gate map (M4.4): covers ui::egui_app::machines_pane, ui::state_setup_mount, app::machine::library.

use super::*;
use crate::state::{CommandKind, ErrorScope};

#[test]
fn a_file_with_a_text_for_its_spindle_limit_is_refused_with_the_file_and_the_field() {
    let text = include_str!("../../../../../../assets/machines/fehlmann-picomax55.mch");
    let mut file: serde_json::Value = serde_json::from_str(text).expect("json");
    file["kinematics"]["default"]["parts"][1]["parts"][0]["spindle"]["max_speed"] = "4500".into();
    let path = std::env::temp_dir().join(format!("camcraft_ui_file_limits_{}.mch", std::process::id()));
    std::fs::write(&path, file.to_string()).expect("write the fixture file");
    let mut h = blank_harness();
    h.state_mut().state.pending.push_back(CommandKind::LoadMachineFile(path.clone()));
    h.run_steps(5);
    let _ = std::fs::remove_file(&path);
    let state = &h.state().state;
    assert!(camcraft_app::machine::of(&state.world).1.is_none(), "nothing mounted: {}", *state.status);
    assert!(!state.history.can_undo(), "a refusal never enters the history");
    let why = state.error_for(ErrorScope::Setup).expect("the setup shows the reason").to_string();
    let name = path.file_name().and_then(|n| n.to_str()).expect("a name");
    assert!(why.contains(name), "names the file: {why}");
    assert!(why.contains("spindle max_speed: \"4500\" must be a number above 0"), "names the value: {why}");
}
