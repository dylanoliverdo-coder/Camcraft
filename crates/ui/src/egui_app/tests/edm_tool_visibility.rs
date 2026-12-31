//! #2011: EDM tool visibility matches selectable machine kinds (Wire EDM has a
//! wire tool; Sinker Electrode stays hidden when Sinker EDM is not selectable).
//! Provenance: our own structural UI tests over the tool library and tool editor.
//! Gate map (#2011): covers ui::machine_modes, ui::egui_app::tool_library_dialog, ui::egui_app::tool_settings.

use camcraft_app::machine::{Kind as MachineKind, parse_mch};
use camcraft_app::model;
use camcraft_app::tools::ToolKind;
use super::tool_library_editor::{draft, library_window, open_types};
use super::*;

const SINKER_MCH: &str = r#"{
  "general": { "model": "SYNTH SINKER", "vendor": "Camcraft", "kind": "sinker_edm" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [ { "id": "base", "name": "table", "type": "table", "parts": [
      { "id": "x", "name": "X", "type": "linear", "parts": [ { "id": "y", "name": "Y", "type": "linear" } ] },
      { "id": "z", "name": "Z", "type": "linear", "parts": [ { "id": "head", "name": "ram", "type": "head" } ] }
    ] } ] } },
  "edm": { "conditions": [ { "id": "S1", "name": "synthetic", "gap": 0.05, "undersize": 0.1, "role": "rough" } ] }
}"#;

fn open_tool_library() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1200.0))
        .build_ui_state(frame, ShellUi::blank());
    h.run_steps(2);
    h.get_by_label("Library menu").click();
    h.run_steps(2);
    h.get_by_label("Tools…").click();
    h.run_steps(3);
    h
}

/// Lift the check "Fits" and open each group of the Library page.
fn show_every_kind(h: &mut Harness<'static, ShellUi>) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.fits = false;
        v.shelf.library.browse.open = Some((0..12).collect());
    }
    h.run_steps(4);
}

#[test]
fn sinker_electrode_is_hidden_when_sinker_edm_is_not_selectable_and_wire_is_offered() {
    let mut h = open_tool_library();
    let sinker_selectable = crate::machine_modes::MACHINE_MODES
        .iter()
        .any(|(k, _, _)| *k == MachineKind::SinkerEdm);
    show_every_kind(&mut h);
    assert_eq!(
        h.query_all_by_label("EDM-E10X6").next().is_some(),
        sinker_selectable,
        "Sinker Electrode catalog entry must only be visible when Sinker EDM is selectable"
    );
    assert!(
        h.query_all_by_label("EDM-W025").next().is_some(),
        "Wire EDM is selectable, so the wire catalog entry must be visible"
    );


    super::tool_library_editor::click_window_button(&mut h, "New tool…");
    h.run_steps(3);
    open_types(&mut h);
    assert_eq!(
        h.query_by_label("Sinker electrode").is_some(),
        sinker_selectable,
        "Sinker electrode type must only be offered when Sinker EDM is selectable"
    );
    assert!(
        h.query_by_label("EDM wire").is_some(),
        "EDM wire type must be offered when Wire EDM is selectable"
    );

    // Selecting "EDM wire" seeds wire defaults, hides spindle rpm / corner radius,
    // and adds a valid Wire tool to the document.
    h.get_by_label("EDM wire").click_accesskit();
    h.run_steps(3);
    assert_eq!(draft(&mut h).tool_kind(), ToolKind::Wire);
    assert!(library_window(&h).query_all_by_label("Wire diameter").next().is_some(), "Wire diameter label shown");
    assert!(library_window(&h).query_by_label("Spindle rpm").is_none(), "wire has no spindle rpm");
    assert!(library_window(&h).query_by_label("Corner radius").is_none(), "wire has no corner radius");
    draft(&mut h).name = "ShopWire025".into();
    h.run_steps(2);
    h.get_by_label("Add tool").click_accesskit();
    h.run_steps(3);
    let saved = model::find_by_name(&h.state().state.world, "ShopWire025")
        .and_then(|e| model::tool_of(&h.state().state.world, &e))
        .expect("wire tool added via UI");
    assert_eq!(saved.kind, ToolKind::Wire);
    assert_eq!((saved.diameter, saved.rpm, saved.corner_r), (0.25, 0.0, 0.0));
}

#[test]
fn sinker_electrode_is_offered_only_when_sinker_edm_is_selectable_or_mounted() {
    let without_sinker = [(MachineKind::Mill, "Milling", "VMC 3-axis")];
    assert!(!crate::machine_modes::tool_kind_offered_for(
        ToolKind::Electrode,
        &without_sinker,
        &[MachineKind::Mill],
    ));
    let with_sinker = [
        (MachineKind::Mill, "Milling", "VMC 3-axis"),
        (MachineKind::SinkerEdm, "Sinker EDM", "Sinker"),
    ];
    assert!(crate::machine_modes::tool_kind_offered_for(
        ToolKind::Electrode,
        &with_sinker,
        &[MachineKind::Mill],
    ));
    assert!(crate::machine_modes::tool_kind_offered_for(
        ToolKind::Electrode,
        &without_sinker,
        &[MachineKind::SinkerEdm],
    ));

    // Mounting a custom Sinker EDM in the UI makes EDM-E10X6 and "Sinker electrode" visible together.
    let mut h = open_tool_library();
    let m = parse_mch(SINKER_MCH).expect("sinker parses");
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::EditMachineApply { path: "sinker.mch".into(), machine: Box::new(m) });
    h.run_steps(3);
    show_every_kind(&mut h);
    assert!(
        h.query_all_by_label("EDM-E10X6").next().is_some(),
        "mounting a Sinker EDM must reveal EDM-E10X6 in the catalog"
    );
    super::tool_library_editor::click_window_button(&mut h, "New tool…");
    h.run_steps(3);
    open_types(&mut h);
    assert!(
        h.query_by_label("Sinker electrode").is_some(),
        "mounting a Sinker EDM must offer Sinker electrode in New Tool"
    );
}
