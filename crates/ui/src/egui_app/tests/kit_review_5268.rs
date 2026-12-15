//! #5268 review fixes of the kit form controls (PR 3 of #655): the kit's
//! widget registry holds one frame, a number row keeps no draft after the
//! user leaves it, and a drop-down with a stale index takes a pick of the
//! name that it shows.
//! Provenance: our own tests over our own shell and seam.

use egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::untouched_fields::{Leave, click_in_and_out};
use super::*;
use crate::state::SetupPage;

fn registry_len() -> usize {
    solidcraft_ui_registry::rects("").len() + solidcraft_ui_registry::handles("").len()
}

/// The shell clears the kit's registry as each frame starts: 100 frames of
/// a page with kit number fields and kit check boxes leave the entry count
/// of the first frame (before the fix it grew by 2 for each control in
/// each frame).
#[test]
fn the_kit_registry_does_not_grow_over_frames() {
    let mut h = shell_harness();
    h.run();
    h.get_by_label("Tool and cutting data").click();
    // #5955: no status toast, whose close would go with its lifetime.
    h.state_mut().state.status.clear();
    h.run_steps(3);
    let first = registry_len();
    let widgets = solidcraft_ui_registry::rects("dialog:widget:").len();
    assert!(widgets >= 2, "the page draws kit controls that publish ({widgets})");
    h.run_steps(100);
    assert_eq!(registry_len(), first, "the registry holds one frame of entries");
}

fn spin_value(h: &Harness<'static, ShellUi>, label: &str) -> Option<f64> {
    h.query_all_by_role_and_label(Role::SpinButton, label).next().and_then(|n| n.accesskit_node().numeric_value())
}

/// Spindle speed: Tab (or Escape) in and out, then a `ChangeTool` sets a
/// new rpm; the field shows the new rpm, not a draft of the old one.
#[test]
fn spindle_speed_shows_a_command_change_after_the_field_is_left() {
    for leave in [Leave::Tab, Leave::Escape] {
        let mut h = shell_harness();
        h.run();
        h.get_by_label("Tool and cutting data").click();
        h.run_steps(3);
        let name = h.state().state.op_ui.tool.clone();
        click_in_and_out(&mut h, "Spindle speed", 0, leave, "");
        let tool = model::find_by_name(&h.state().state.world, &name)
            .and_then(|e| model::tool_of(&h.state().state.world, &e))
            .unwrap_or_else(|| panic!("tool {name} is in the document"));
        let rpm = tool.rpm + 1234.0;
        h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: name.clone(), tool: camcraft_app::tools::Tool { rpm, ..tool } });
        h.run_steps(3);
        assert_eq!(spin_value(&h, "Spindle speed"), Some(rpm), "{leave:?}: the field shows the new rpm");
    }
}

/// The stated nose figure: Tab in and out, then `SetupNoseToAxis` sets a
/// new figure; the field shows it.
#[test]
fn stated_nose_shows_a_command_change_after_the_field_is_left() {
    const ARC4: &str = "Tormach 770MX + microARC 4";
    const NOSE: &str = "spindle nose to rotary centerline";
    let mut h = shell_harness();
    let pending = &mut h.state_mut().state.pending;
    pending.push_back(CommandKind::LoadBuiltinMachine(ARC4.into()));
    pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    pending.push_back(CommandKind::SetupNoseToAxis { setup: "Setup1".into(), value: Some(250.0) });
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    h.run_steps(3);
    click_in_and_out(&mut h, NOSE, 0, Leave::Tab, "");
    h.state_mut().state.pending.push_back(CommandKind::SetupNoseToAxis { setup: "Setup1".into(), value: Some(300.0) });
    h.run_steps(3);
    assert_eq!(spin_value(&h, NOSE), Some(300.0), "the field shows the new figure");
}

#[derive(Default)]
struct Pick {
    idx: usize,
    changes: usize,
}

/// A drop-down whose index is past its list shows the last name; a pick of
/// that name writes its index and reports a change.
#[test]
fn a_stale_index_takes_a_pick_of_the_shown_name() {
    let mut h = crate::egui_app::test_harness::Harness::builder().build_ui_state(
        |ui, p: &mut Pick| {
            crate::egui_app::layout::prop_row(ui, "Shape", |ui| {
                let r = crate::egui_app::fields::combo(ui, "kit5268", &mut p.idx, &["Flat", "Ball", "Bull"]);
                p.changes += usize::from(r.changed());
            });
        },
        Pick { idx: 7, changes: 0 },
    );
    h.run();
    assert_eq!((h.state().idx, h.state().changes), (7, 0), "a draw writes nothing");
    h.get_by_role_and_label(Role::ComboBox, "Shape").click();
    h.run();
    // The open list is drawn after the closed box, so its row is the last.
    h.query_all_by_label("Bull").last().unwrap_or_else(|| panic!("the open list shows Bull")).click();
    h.run();
    assert_eq!((h.state().idx, h.state().changes), (2, 1), "the pick writes the index of the shown name");
}
