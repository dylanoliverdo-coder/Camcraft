//! #535: the wire EDM through the real shell - the machine editor's
//! wire section (keys, codes, condition table, "not stated" where
//! absent, a refusal by name, one undo step) and the Wire Contour's
//! page (no Tool row, quick-add naming the machine's first condition,
//! a side edit that is one undo step). Structural only: no golden PNG.
//! Provenance: our own tests over the synthetic fixture (invented
//! codes, no vendor manual); specced from the issue's "Done means".
//!
//! Gate map (M4.4): covers ui::egui_app::machine_edm, ui::egui_app::machine_editor, ui::egui_app::op_page, ui::actions, app::machine::holders.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;
use crate::egui_app::machine_editor::MachineEditor;

const FIXTURE: &str = include_str!("../../../../app/tests/edm/wire-iso-fixture.mch");

fn wire_machine() -> camcraft_app::machine::Machine {
    camcraft_app::machine::parse_mch(FIXTURE).expect("the fixture parses")
}

fn mount(h: &mut Harness<'static, ShellUi>, m: camcraft_app::machine::Machine) {
    h.state_mut().state.pending.push_back(CommandKind::EditMachineApply { path: "wire-test.mch".to_owned(), machine: Box::new(m) });
    h.run();
}

fn type_into(h: &mut Harness<'static, ShellUi>, field: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, field).scroll_to_me();
    h.run_steps(4);
    h.get_by_role_and_label(Role::TextInput, field).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    h.get_by_role_and_label(Role::TextInput, field).type_text(text);
    h.run_steps(3);
}

fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(label).click();
    h.run_steps(3);
}

/// Click the enabled button of that label (the op pane's own Apply
/// stands dark beside the machine window's).
fn press_live(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.query_all_by_label(label).find(|n| !n.accesskit_node().is_disabled()).expect("a live button").scroll_to_me();
    h.run_steps(4);
    h.query_all_by_label(label).find(|n| !n.accesskit_node().is_disabled()).expect("a live button").click();
    h.run_steps(3);
}

fn mounted(h: &Harness<'static, ShellUi>) -> camcraft_app::machine::Machine {
    camcraft_app::machine::of(&h.state().state.world).1.expect("a machine is mounted")
}

#[test]
fn the_machine_editor_states_the_wire_section_refuses_by_name_and_undoes_in_one_step() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run();
    let mut bare = wire_machine();
    bare.edm = None;
    bare.edm_codes.clear();
    mount(&mut h, bare.clone());
    h.state_mut().state.machine_editor = Some(MachineEditor { path: "wire-test.mch".to_owned(), machine: bare.clone(), setup: None });
    h.run_steps(3);
    // Nothing is stated: every wire value wears "not stated"; no spindle.
    assert!(h.query_all_by_label("not stated").count() >= 8, "absent values say so");
    assert!(h.query_by_label("Spindle (rpm)").is_none(), "a wire EDM has no spindle");
    press(&mut h, "add condition");
    type_into(&mut h, "Condition 1 id", "C110");
    // A condition code without {id}: refused by name, nothing mounts.
    press(&mut h, "code condition");
    type_into(&mut h, "Code condition", "FX-COND");
    press_live(&mut h, "Apply");
    let status = h.state().state.status.clone();
    assert!(status.contains("edm.codes.condition") && status.contains("{id}"), "refused by name: {status}");
    assert_eq!(mounted(&h).edm, None, "a refused edit mounts nothing");
    assert!(h.state().state.machine_editor.is_some(), "the draft stays for the user to fix");
    // With {id} it applies, as one command.
    type_into(&mut h, "Code condition", "FX-COND {id}");
    press_live(&mut h, "Apply");
    let m = mounted(&h);
    assert_eq!(m.edm_codes.get("condition").map(String::as_str), Some("FX-COND {id}"));
    assert_eq!(m.edm.as_ref().map(|e| e.conditions.len()), Some(1));
    assert_eq!(m.edm.as_ref().map(|e| e.conditions[0].id.as_str()), Some("C110"));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    let m = mounted(&h);
    assert_eq!((m.edm, m.edm_codes.is_empty()), (None, true), "one undo takes the whole edit back");
}

#[test]
fn a_wire_contour_quick_adds_with_the_first_condition_and_mounted_wire_tool() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run();
    mount(&mut h, wire_machine());
    h.state_mut().state.pending.push_back(CommandKind::AddTool {
        name: "EDM-W025".into(),
        tool: camcraft_app::wire_tools::wire_tool(0.25),
    });
    h.run_steps(2);
    let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("the kind exists");
    crate::actions::add_operation(&mut h.state_mut().state, kind);
    h.run_steps(3);
    let name = h.state().state.selected_operation().expect("the op is created and selected");
    let op = camcraft_app::model::find_by_name(&h.state().state.world, &name)
        .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
        .expect("the operation exists");
    let camcraft_app::operation::OpParams::WireContour(w) = &op.params else { panic!("a wire contour") };
    assert_eq!(w.condition, "C110", "quick-add names the machine's first condition");
    assert_eq!(op.tool, "EDM-W025", "the op mounts the wire tool");
    assert!(h.query_by_label("Tool").is_some(), "Wire Contour shows the Tool row");
    // The side is one undo step.
    let side0 = w.side;
    assert!(h.query_by_label("Flood").is_none(), "a wire EDM has no coolant row");
    h.query_all_by_role(Role::ComboBox)
        .find(|n| n.accesskit_node().value().as_deref().is_some_and(|v| v.starts_with("Die")))
        .expect("the side combo")
        .click();
    h.run_steps(3);
    press(&mut h, "Punch - the wire runs outside the profile");
    press(&mut h, "Apply");
    let side = |h: &Harness<'static, ShellUi>| {
        let e = camcraft_app::model::find_by_name(&h.state().state.world, &name).expect("op");
        match camcraft_app::model::operation_of(&h.state().state.world, &e).map(|o| o.params) {
            Some(camcraft_app::operation::OpParams::WireContour(w)) => Some(w.side),
            _ => None,
        }
    };
    assert_ne!(side(&h), Some(side0), "Apply changed the side");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(side(&h), Some(side0), "one undo restores it");
}

pub(super) fn editor_harness(machine: camcraft_app::machine::Machine, path: &str) -> Harness<'static, crate::state::State> {
    let mut state = crate::state::State::new();
    state.pending.push_back(CommandKind::EditMachineApply { path: path.to_owned(), machine: Box::new(machine.clone()) });
    state.drain_actions();
    state.machine_editor = Some(MachineEditor { path: path.to_owned(), machine, setup: None });
    let mut h = Harness::builder()
        .with_size(Vec2::new(900.0, 1600.0))
        .build_ui_state(crate::egui_app::machine_editor::test_frame(), state);
    h.run_steps(3);
    h
}

/// #1119: every input in the Wire EDM machine editor carries an accessible name.
#[test]
fn the_wire_machine_editor_names_every_input() {
    let mut m = wire_machine();
    if let Some(edm) = m.edm.as_mut() {
        edm.lower_guide_z.get_or_insert(0.0);
        edm.upper_guide_z.get_or_insert(50.0);
        edm.max_taper_deg.get_or_insert(10.0);
        if edm.wire_diameters.is_empty() {
            edm.wire_diameters.push(0.25);
        }
        if let Some(c) = edm.conditions.first_mut() {
            c.gap.get_or_insert(0.02);
            c.wire_diameter.get_or_insert(0.25);
        }
    }
    let h = editor_harness(m, "wire-test.mch");
    let (bad, seen) = super::super::fixture_plate_tests::unnamed_inputs(&h);
    assert!(seen >= 10, "only {seen} inputs found in wire machine editor");
    assert!(bad.is_empty(), "unnamed inputs in wire machine editor: {bad:?}");
}

/// #1119: every input in the mill/lathe machine editor carries an accessible name.
#[test]
fn the_mill_machine_editor_names_every_input() {
    let mut state = crate::state::State::new();
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    state.drain_actions();
    let mut m = camcraft_app::machine::of(&state.world).1.expect("770MX mounted");
    m.spindle_min.get_or_insert(100.0);
    m.spindle_max.get_or_insert(10_000.0);
    m.spindle_power.get_or_insert(1.5);
    m.spindle_d.get_or_insert(60.0);
    m.spindle_len.get_or_insert(90.0);
    m.max_tool_length.get_or_insert(150.0);
    m.max_tool_diameter.get_or_insert(50.0);
    m.tool_count.get_or_insert(10);
    if let Some(a) = m.axes.first_mut() {
        a.rapid.get_or_insert(5000.0);
        a.feed.get_or_insert(2000.0);
        a.travel.get_or_insert((-100.0, 100.0));
        a.resolution.get_or_insert(0.001);
    }
    m.coolants.push(camcraft_app::machine::Coolant {
        name: "ShopAir".to_owned(),
        m_code: "M7".to_owned(),
    });
    let h = editor_harness(m, "mill-test.mch");
    let (bad, seen) = super::super::fixture_plate_tests::unnamed_inputs(&h);
    assert!(seen >= 20, "only {seen} inputs found in mill machine editor");
    assert!(bad.is_empty(), "unnamed inputs in mill machine editor: {bad:?}");
}

/// #1499: the wire section states the tank and the flushing, each "not
/// stated" until chosen; a choice lands in the editor's draft (Apply
/// mounts it as one undoable `EditMachineApply`, as every key above).
#[test]
fn the_wire_machine_editor_states_tank_and_flushing() {
    let mut m = wire_machine();
    if let Some(e) = m.edm.as_mut() {
        e.tank = Some(camcraft_app::machine::Tank::Submerged);
    }
    let mut h = editor_harness(m, "wire-test.mch");
    let combo = |h: &Harness<'static, crate::state::State>, label: &str| {
        h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(label)).value()
    };
    assert_eq!(combo(&h, "Tank").as_deref(), Some("submerged"));
    assert_eq!(combo(&h, "Flushing").as_deref(), Some("not stated"));
    h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some("Flushing")).click();
    h.run_steps(3);
    h.get_by_label("high").click();
    h.run_steps(3);
    let draft = h.state().machine_editor.as_ref().and_then(|ed| ed.machine.edm.clone()).expect("the draft states edm");
    assert_eq!(draft.flushing, Some(camcraft_app::machine::Flushing::High));
    assert_eq!(draft.tank, Some(camcraft_app::machine::Tank::Submerged), "the other choice is untouched");
}

/// #2686: the wire section states the flushing of the skim passes. The
/// choice is offered only with the rough cut's flushing stated, and it
/// goes when that is taken back (the machine law: no skim flushing
/// without a flushing).
#[test]
fn the_wire_machine_editor_states_the_skim_flushing_only_with_a_flushing() {
    use camcraft_app::machine::Flushing;
    let skim = |h: &Harness<'static, crate::state::State>| {
        let n = h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some("Skim flushing"));
        (n.value(), n.accesskit_node().is_disabled())
    };
    let h = editor_harness(wire_machine(), "wire-test.mch");
    assert_eq!(skim(&h), (Some("not stated".to_owned()), true), "no flushing stated: not offered");

    let mut m = wire_machine();
    if let Some(e) = m.edm.as_mut() {
        e.flushing = Some(Flushing::High);
    }
    let mut h = editor_harness(m, "wire-test.mch");
    assert_eq!(skim(&h), (Some("not stated".to_owned()), false));
    h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some("Skim flushing")).click();
    h.run_steps(3);
    h.get_by_label("low").click();
    h.run_steps(3);
    let draft = |h: &Harness<'static, crate::state::State>| h.state().machine_editor.as_ref().and_then(|ed| ed.machine.edm.clone()).expect("the draft states edm");
    assert_eq!((draft(&h).flushing, draft(&h).skim_flushing), (Some(Flushing::High), Some(Flushing::Low)));

    // Taking the flushing back takes the skim flushing with it.
    if let Some(e) = h.state_mut().machine_editor.as_mut().and_then(|ed| ed.machine.edm.as_mut()) {
        e.flushing = None;
    }
    h.run_steps(3);
    assert_eq!(draft(&h).skim_flushing, None);
    assert!(draft(&h).is_sane(), "the draft stays a machine the Apply takes");
}
