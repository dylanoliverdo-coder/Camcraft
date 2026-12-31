//! #5038: the direct number fields of the tool and machine pages (the
//! turning cutting data, the cutter shape, the tool library's recipe
//! speeds, holder form, component gauge and stack, the machine file's
//! axis chain and the machine editor). Each is clicked in and left by Tab
//! without typing: the value keeps its bits and the command history does
//! not change.
//! Provenance: our own keyboard tests over the shipping pages.

use camcraft_app::component::ADAPTIVE_PORT;
use camcraft_app::holder_library::{self, BT40, HolderShape, ShapeClamp};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::untouched_fields::{Leave, click_in_and_out, type_digits};
use super::*;

type H = Harness<'static, ShellUi>;

/// Click `label` in and out by Tab; the history keeps its length.
fn pin(h: &mut H, label: &str) {
    let done = h.state().state.history.done_len();
    click_in_and_out(h, label, 0, Leave::Tab, "");
    assert_eq!(h.state().state.history.done_len(), done, "{label}: history");
}

/// The full accessible name of the first spin button whose name starts
/// with `head` (a cell named by its column and its row).
fn name_starting(h: &H, head: &str) -> String {
    h.query_all_by_role(Role::SpinButton)
        .find_map(|n| n.accesskit_node().label().filter(|l| l.starts_with(head)).map(|l| l.to_string()))
        .unwrap_or_else(|| panic!("a spin button named {head}..."))
}

const TURNING: camcraft_app::tools::TurningData = camcraft_app::tools::TurningData { vc: 1900.0, feed_per_rev: 0.0009, max_rpm: Some(90_000.5) };
const INSERT: &str = "Shop insert";

/// A turning tool of an inch document (a lens with fewer digits than the
/// stored value), open in the tool editor with its cutting data.
fn turning_editor() -> H {
    let mut h = shell_harness();
    let mut tool = camcraft_app::tools::catalog().into_iter().find(|(name, _)| *name == "TN-1600-0R8").expect("catalog insert").1;
    tool.turning = Some(TURNING);
    let state = &mut h.state_mut().state;
    state.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    state.pending.push_back(CommandKind::AddTool { name: INSERT.into(), tool });
    h.run_steps(3);
    super::tool_library_editor::open_in_window(&mut h, INSERT);
    super::tool_library_editor::click_window_button(&mut h, crate::egui_app::tool_library_dialog::recipes_tab::TAB);
    h.get_by_role_and_label(Role::SpinButton, "Surface speed").scroll_to_me();
    h.run_steps(8);
    h
}

/// The turning rows, clicked in and left without typing.
#[test]
fn turning_cutting_data_left_untouched_keeps_the_draft() {
    let mut h = turning_editor();
    pin(&mut h, "Surface speed");
    assert_eq!(super::tool_library_editor::draft(&mut h).turning, Some(TURNING));
}

/// 1950 m/min is valid, but is over the old 6000 ft/min display cap: it
/// lands as typed, and the other two values keep their bits.
#[test]
fn an_imperial_turning_edit_lands_above_the_old_display_cap() {
    use egui::accesskit::{Action, ActionData, ActionRequest};
    let mut h = turning_editor();
    let (target_node, target_tree) = h.get_by_role_and_label(Role::SpinButton, "Surface speed").accesskit_node().locate();
    h.event(egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::SetValue,
        target_node,
        target_tree,
        data: Some(ActionData::NumericValue(1950.0 / 0.3048)),
    }));
    h.run_steps(3);
    super::tool_library_editor::click_window_button(&mut h, "Apply");
    let landed = super::tool_library_editor::tool(&h, INSERT).turning.expect("turning data");
    assert!((landed.vc - 1950.0).abs() < 1e-9);
    assert_eq!((landed.feed_per_rev, landed.max_rpm), (TURNING.feed_per_rev, TURNING.max_rpm));
}

/// The cutter view's length cell (`len_cell`) and its angle cell, in mm
/// and in inches.
#[test]
fn cutter_length_and_angle_cells_left_untouched_keep_the_draft() {
    for unit in [Unit::Millimeters, Unit::Inches] {
        let mut h = super::tool_cutter_params::cutter_tab();
        h.state_mut().state.pending.push_back(CommandKind::SetUnits(unit));
        h.run_steps(2);
        let t = &mut h.state_mut().state.tool_ui;
        t.kind = 3;
        t.diameter = 6.123_456_789;
        t.tip_angle = 118.123_456_789;
        h.run_steps(3);
        for label in ["cutter Ø", "point angle °"] {
            pin(&mut h, label);
        }
        let t = &h.state().state.tool_ui;
        assert_eq!(t.diameter.to_bits(), 6.123_456_789_f64.to_bits(), "{unit:?}: diameter");
        assert_eq!(t.tip_angle.to_bits(), 118.123_456_789_f64.to_bits(), "{unit:?}: tip angle");
    }
}

#[test]
fn recipe_speeds_left_untouched_keep_the_row() {
    use super::tool_library_recipe_speeds::{brass, field_name, open};
    use crate::egui_app::tool_library_dialog::recipes_speeds::{FZ, VC};
    let mut h = shell_harness();
    open(&mut h);
    let before = brass(&mut h);
    for what in [VC, FZ] {
        pin(&mut h, &field_name(what));
    }
    let after = brass(&mut h);
    assert_eq!((after.rpm.to_bits(), after.feed.to_bits()), (before.rpm.to_bits(), before.feed.to_bits()));
}

#[test]
fn holder_form_gauge_length_left_untouched_keeps_the_draft() {
    use super::tool_library_components::{lib_dir, shell};
    use super::tool_library_holder_form::{holder_shop, open_holders, set_filter};
    let dir = lib_dir("5038-holder");
    let mut h = shell(&dir);
    holder_shop(&mut h);
    open_holders(&mut h);
    set_filter(&mut h, "shrink 20");
    super::tool_library_holders_ui::edit_holder(&mut h, "Shrink 20");
    let gauge = |h: &H| {
        h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).and_then(|d| d.shape.as_ref()).map(|s| s.gauge_len.to_bits())
    };
    assert!(gauge(&h).is_some(), "the holder form drafts a shape");
    // #5038 red check: the gauge length holds more digits than it shows.
    type_digits(&mut h, crate::egui_app::tool_library_dialog::holder_form::GAUGE, 0, "87.123456789");
    let before = gauge(&h);
    assert_eq!(before, Some(87.123_456_789_f64.to_bits()), "the typed gauge length is in the draft");
    pin(&mut h, crate::egui_app::tool_library_dialog::holder_form::GAUGE);
    assert_eq!(gauge(&h), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_gauge_left_untouched_keeps_the_draft() {
    use super::tool_library_components::{lib_dir, shell};
    use super::tool_library_editor::click_window_button;
    let dir = lib_dir("5038-gauge");
    let mut h = shell(&dir);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(2);
    click_window_button(&mut h, crate::egui_app::tool_library_dialog::HOLDERS_PAGE);
    let lib = holder_library::find("BT40 Shrink 20 mm").expect("BT40 Shrink 20 mm");
    let shape = HolderShape { taper: BT40, clamp: ShapeClamp::Shrink, bore: 20.0, gauge_len: lib.gauge_len, nose_d: 33.0, largest_d: 50.0 };
    let (kind, geometry) = (shape.kind().expect("codes"), shape.geometry(ADAPTIVE_PORT).expect("draws"));
    let _ = super::tool_library_generic_gauge::open_holder(&mut h, "user:holder:5038", "BT40 Shrink 20 mm", kind, geometry);
    // #5038 red check: the gauge holds more digits than it shows.
    type_digits(&mut h, crate::egui_app::tool_library_dialog::component_edit::GAUGE, 0, "87.123456789");
    let g = |h: &H| h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).and_then(|d| d.gauge).map(f64::to_bits);
    let g0 = g(&h);
    assert_eq!(g0, Some(87.123_456_789_f64.to_bits()), "the typed gauge is in the draft");
    pin(&mut h, crate::egui_app::tool_library_dialog::component_edit::GAUGE);
    assert_eq!(g(&h), g0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stack_turn_and_stick_out_left_untouched_keep_the_draft() {
    use super::tool_library_components::{A, lib_dir, shell, shop};
    use super::tool_library_editor::open_in_window;
    let dir = lib_dir("5038-stack");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    let links = |h: &H| format!("{:?}", h.state().state.tool_library.as_ref().and_then(|v| v.stack.as_ref()).map(|d| d.links.clone()));
    // #5038 red check: each cell holds more digits than it shows.
    for (head, digits) in [("Turn", "12.3456789"), ("Stick-out", "45.6789123")] {
        let name = name_starting(&h, head);
        type_digits(&mut h, &name, 0, digits);
    }
    let before = links(&h);
    for head in ["Turn", "Stick-out"] {
        let name = name_starting(&h, head);
        pin(&mut h, &name);
    }
    assert_eq!(links(&h), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn axis_direction_cells_left_untouched_keep_the_draft() {
    use super::machines_axis_chain::{about, blank_mill};
    use super::machines_edit::{draft_at, press, type_into};
    let (mut h, dir) = blank_mill("5038-axis");
    type_into(&mut h, "New axis", "a");
    about(&mut h, "Rotary turns about", "-X");
    press(&mut h, "Add axis");
    let pointer = "/kinematics/default/parts/0/parts/3/axis";
    let before = draft_at(&h, pointer);
    assert!(before.is_some(), "A has an axis");
    for word in ["x", "y", "z"] {
        pin(&mut h, &format!("A axis {word}"));
    }
    assert_eq!(draft_at(&h, pointer), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tool_changer_slots_left_untouched_keep_the_draft() {
    let machine = camcraft_app::machine::Machine { tool_count: Some(24), ..Default::default() };
    let mut h = super::machine_wire_edm::editor_harness(machine, "slots-5038.mch");
    let done = h.state().history.done_len();
    click_in_and_out(&mut h, "Tool changer slots", 0, Leave::Tab, "");
    assert_eq!(h.state().history.done_len(), done);
    assert_eq!(h.state().machine_editor.as_ref().and_then(|e| e.machine.tool_count), Some(24));
}
