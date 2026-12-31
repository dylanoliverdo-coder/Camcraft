//! #4476: the Stock page's "Hole pattern" form - each pattern on a
//! stock-only setup as one undo step, the same operations the MCP tool
//! `add_hole_pattern` makes, a profile's circles as its points, and plain
//! refusals that change nothing.
//! Provenance: our own Stock page, app commands and egui test harness.

use std::sync::Arc;

use camcraft_app::geometry::{Point3, transform_point};
use camcraft_app::project::params_to_json;
use camcraft_app::sketch;
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};

use super::super::dxf_profile::place;
use super::*;
use crate::state::DxfSource;

const ADD_HOLES: &str = "Add hole pattern";
const DRILL: &str = "DR-0600";
const SPOT: &str = "DR-0400";
const MILL: &str = "EM-0600-4FL";
const THREAD_MILL: &str = "TM-0600-P125";

fn page(shell: ShellUi) -> H {
    let mut shell = shell;
    shell.state.ui_target = UiTarget::Stock;
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 3000.0)).build_ui_state(frame_undrained, shell);
    h.run_steps(2);
    h
}

fn stocked(tools: &[&str]) -> ShellUi {
    let mut shell = ShellUi::blank();
    apply_box_stock(&mut shell.state);
    rack(&mut shell.state, tools);
    shell
}

/// Replace a field's whole text and commit it.
fn set(h: &mut H, role: Role, label: &str, text: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(role, label).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run_steps(2);
}

/// Choose `option` in the open menu; the combo's own face can carry the
/// same word, and the menu is drawn last.
fn pick(h: &mut H, combo: &str, option: &str) {
    open_combo(h, combo);
    let item = h.query_all_by_label(option).last().unwrap_or_else(|| panic!("{combo} offers {option}"));
    item.click();
    h.run_steps(2);
}

fn add(h: &mut H) {
    let button = h.get_by_role_and_label(Role::Button, ADD_HOLES);
    assert!(!button.accesskit_node().is_disabled(), "{ADD_HOLES} is enabled");
    button.click();
    h.run_steps(2);
}

/// The operation's params as the project file writes them, under its kind key.
fn params(st: &State, name: &str) -> Value {
    let op = model::find_by_name(&st.world, name).and_then(|e| model::operation_of(&st.world, &e));
    let op = op.unwrap_or_else(|| panic!("no operation {name}: {}", st.status));
    assert_eq!(op.src, SrcRef::Stock, "{name} stands on the stock");
    params_to_json(&op.params)
}

fn centres(p: &Value, kind: &str) -> Vec<(f64, f64)> {
    p[kind]["holes"]
        .as_array()
        .map(|holes| holes.iter().map(|h| (h["xy"][0].as_f64().unwrap(), h["xy"][1].as_f64().unwrap())).collect())
        .unwrap_or_default()
}

fn near(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p.0 - q.0).abs() < 1e-6 && (p.1 - q.1).abs() < 1e-6)
}

fn mcp(st: &mut State, tool: &str, arguments: Value) -> Value {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } });
    let answer = camcraft_app::mcp::answer_live(&st.world, &mut st.history, None, &request.to_string());
    let reply: Value = serde_json::from_str(&answer.reply.expect("MCP reply")).expect("JSON");
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    reply["result"]["structuredContent"].clone()
}

#[test]
fn stock_hole_pattern_bolt_circle_with_spot_is_one_undo_step() {
    let mut h = page(stocked(&[DRILL, SPOT]));
    for (role, label) in [(Role::ComboBox, "Pattern"), (Role::ComboBox, "Operation"), (Role::ComboBox, "Hole tool"), (Role::TextInput, "Points")] {
        h.get_by_role_and_label(role, label);
    }
    for label in ["Hole diameter", "Hole depth"] {
        h.get_by_role_and_label(Role::SpinButton, label);
    }
    for label in ["Through", "Spot drill first"] {
        h.get_by_role_and_label(Role::CheckBox, label);
    }
    open_combo(&mut h, "Pattern");
    for option in ["Line", "Grid", "Bolt circle"] {
        assert!(h.query_by_label(option).is_some(), "the pattern menu offers {option}");
    }
    choose(&mut h, "Bolt circle");
    for label in ["Centre X", "Centre Y", "Circle diameter", "Start angle (deg)"] {
        h.get_by_role_and_label(Role::SpinButton, label);
    }
    h.get_by_role_and_label(Role::ComboBox, "Spacing");
    set(&mut h, Role::SpinButton, "Centre X", "50");
    set(&mut h, Role::SpinButton, "Centre Y", "25");
    set(&mut h, Role::SpinButton, "Circle diameter", "30");
    set(&mut h, Role::TextInput, "Count", "6");
    pick(&mut h, "Hole tool", DRILL);
    h.get_by_role_and_label(Role::CheckBox, "Spot drill first").click();
    h.run_steps(2);
    pick(&mut h, "Spot tool", SPOT);
    h.get_by_role_and_label(Role::SpinButton, "Spot depth");
    assert!(h.query_by_label_contains("6 holes: (65.000, 25.000)").is_some(), "the preview lists the centres before the click");
    {
        let st = &mut h.state_mut().state;
        assert!(st.pending.is_empty(), "form choices only update the draft");
        st.history.mark_clean();
    }
    let before = h.state().state.history.done_len();
    add(&mut h);

    let st = &mut h.state_mut().state;
    assert_eq!(st.history.done_len(), before + 1, "one undo step: {}", st.status);
    assert_eq!(st.history.top_label(), Some("Hole pattern: Drill1"));
    assert!(st.history.is_dirty(), "the add marks the document changed");
    let (spot, main) = (params(st, "Drill1 spot"), params(st, "Drill1"));
    assert_eq!(spot["drill"]["cycle"], json!("spot"));
    let expected: Vec<(f64, f64)> =
        (0..6).map(|i| f64::from(i) * 60f64.to_radians()).map(|a| (50.0 + 15.0 * a.cos(), 25.0 + 15.0 * a.sin())).collect();
    assert!(near(&centres(&main, "drill"), &expected), "{main}");
    assert!(near(&centres(&spot, "drill"), &expected), "{spot}");
    let job = mcp(st, "get_job", json!({}));
    let cycles: Vec<Value> = job["operations"].as_array().unwrap().iter().map(|o| o["params"]["drill"]["cycle"].clone()).collect();
    assert_eq!(cycles.first(), Some(&json!("spot")), "the spot drill runs first: {job}");

    // The same pattern through MCP on the same stock makes the same operations, field for field.
    let mut twin = stocked(&[DRILL, SPOT]);
    let made = mcp(&mut twin.state, "add_hole_pattern", json!({
        "kind": "Drill", "tool": DRILL, "diameter": 6.0, "depth": 10.0,
        "pattern": { "circle": { "center": [50.0, 25.0], "diameter": 30.0, "count": 6 } },
        "spot": { "tool": SPOT, "depth": 1.0 }
    }));
    assert_eq!(made["operations"], json!(["Drill1 spot", "Drill1"]));
    for name in ["Drill1 spot", "Drill1"] {
        let ui = model::find_by_name(&st.world, name).and_then(|e| model::operation_of(&st.world, &e)).unwrap();
        let tw = model::find_by_name(&twin.state.world, name).and_then(|e| model::operation_of(&twin.state.world, &e)).unwrap();
        assert_eq!(params_to_json(&ui.params), params_to_json(&tw.params), "{name}: the form and MCP agree");
        assert_eq!(ui.params, tw.params, "{name}");
    }

    assert!(st.history.undo(&st.world));
    assert!(model::find_by_name(&st.world, "Drill1").is_none());
    assert!(model::find_by_name(&st.world, "Drill1 spot").is_none());
}

#[test]
fn stock_hole_pattern_makes_points_line_grid_and_partial_circle() {
    let mut h = page(stocked(&[DRILL, MILL, THREAD_MILL]));
    let step = |h: &mut H, name: &str, kind: &str, expected: &[(f64, f64)]| {
        let before = h.state().state.history.done_len();
        add(h);
        let st = &h.state().state;
        assert_eq!(st.history.done_len(), before + 1, "{name}: one undo step: {}", st.status);
        assert_eq!(st.history.top_label(), Some(format!("Hole pattern: {name}").as_str()));
        let p = params(st, name);
        assert!(near(&centres(&p, kind), expected), "{name}: {p}");
    };

    pick(&mut h, "Operation", "Bore");
    pick(&mut h, "Hole tool", MILL);
    set(&mut h, Role::SpinButton, "Hole diameter", "12");
    set(&mut h, Role::TextInput, "Points", "10, 5; 20, 5; 30, 15");
    step(&mut h, "Bore1", "bore", &[(10.0, 5.0), (20.0, 5.0), (30.0, 15.0)]);

    pick(&mut h, "Operation", "Thread");
    pick(&mut h, "Hole tool", THREAD_MILL);
    set(&mut h, Role::SpinButton, "Hole diameter", "6.647");
    pick(&mut h, "Pattern", "Line");
    set(&mut h, Role::SpinButton, "Start X", "10");
    set(&mut h, Role::SpinButton, "Start Y", "20");
    set(&mut h, Role::SpinButton, "Pitch", "15");
    set(&mut h, Role::TextInput, "Count", "3");
    set(&mut h, Role::SpinButton, "Angle (deg)", "90");
    step(&mut h, "Thread1", "thread", &[(10.0, 20.0), (10.0, 35.0), (10.0, 50.0)]);

    pick(&mut h, "Operation", "Drill");
    pick(&mut h, "Hole tool", DRILL);
    set(&mut h, Role::SpinButton, "Hole diameter", "6");
    pick(&mut h, "Pattern", "Grid");
    set(&mut h, Role::SpinButton, "Start X", "10");
    set(&mut h, Role::SpinButton, "Start Y", "10");
    set(&mut h, Role::SpinButton, "Pitch X", "20");
    set(&mut h, Role::SpinButton, "Pitch Y", "15");
    set(&mut h, Role::TextInput, "Count X", "3");
    set(&mut h, Role::TextInput, "Count Y", "2");
    set(&mut h, Role::SpinButton, "Angle (deg)", "0");
    step(&mut h, "Drill1", "drill", &[(10.0, 10.0), (30.0, 10.0), (50.0, 10.0), (10.0, 25.0), (30.0, 25.0), (50.0, 25.0)]);

    pick(&mut h, "Pattern", "Bolt circle");
    set(&mut h, Role::SpinButton, "Centre X", "50");
    set(&mut h, Role::SpinButton, "Centre Y", "25");
    set(&mut h, Role::SpinButton, "Circle diameter", "20");
    set(&mut h, Role::TextInput, "Count", "3");
    pick(&mut h, "Spacing", "Span");
    set(&mut h, Role::SpinButton, "Span (deg)", "180");
    step(&mut h, "Drill2", "drill", &[(60.0, 25.0), (50.0, 35.0), (40.0, 25.0)]);

    // An inch document: the point list is read in inches and stored in mm.
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::SetUnits(Unit::Inches));
        st.drain_actions();
    }
    h.run_steps(2);
    pick(&mut h, "Pattern", "Points");
    set(&mut h, Role::TextInput, "Points", "0.5, 0.5; 1, 1");
    assert!(h.query_by_label_contains("2 holes:").is_some(), "the preview follows the units");
    step(&mut h, "Drill3", "drill", &[(12.7, 12.7), (25.4, 25.4)]);
}

/// Three circles of 8 mm and one rectangle on one drawing.
fn circles(name: &str, second_diameter: f64) -> DxfSource {
    let circle = |x: f64, y: f64, r: f64| format!("0\nCIRCLE\n8\nHOLES\n10\n{x}\n20\n{y}\n40\n{r}\n");
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    s.push_str(&circle(10.0, 10.0, 4.0));
    s.push_str(&circle(30.0, 10.0, second_diameter / 2.0));
    s.push_str(&circle(20.0, 25.0, 4.0));
    s.push_str("0\nENDSEC\n0\nEOF\n");
    DxfSource::Bytes { name: name.to_owned(), data: Arc::from(s.into_bytes()) }
}

#[test]
fn stock_profile_circle_centres_fill_the_hole_pattern() {
    let mut h = page(stocked(&[DRILL]));
    place(&mut h, circles("plate.dxf", 8.0), None);
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    let st = &h.state().state;
    let [(profile, entity)] = sketch::sketches(&st.world).try_into().unwrap_or_else(|v: Vec<_>| panic!("one profile: {v:?} {}", st.status));
    let pose = sketch::world_pose(&st.world, &entity).expect("the profile lies on the stock");
    let expected: Vec<(f64, f64)> = [(10.0, 10.0), (30.0, 10.0), (20.0, 25.0)]
        .iter()
        .map(|&(x, y)| transform_point(Point3::new(x, y, 0.0), pose.pos, pose.rot))
        .map(|w| (w.x, w.y))
        .collect();

    h.get_by_role_and_label(Role::Button, "Use circle centres").click();
    h.run_steps(2);
    let text = h.get_by_role_and_label(Role::TextInput, "Points").value().unwrap_or_default();
    assert_eq!(text.split(';').count(), 3, "the three centres: {text} ({})", h.state().state.status);
    assert!(h.state().state.pending.is_empty());
    add(&mut h);
    let st = &h.state().state;
    let p = params(st, "Drill1");
    assert!(near(&centres(&p, "drill"), &expected), "{p}");
    let radii: Vec<f64> = p["drill"]["holes"].as_array().unwrap().iter().map(|h| h["radius"].as_f64().unwrap()).collect();
    assert_eq!(radii, vec![4.0; 3], "the circles' diameter is the hole diameter");

    // Two hole sizes on one profile: refused by name, the form and the document as they were.
    let mut h = page(stocked(&[DRILL]));
    place(&mut h, circles("mixed.dxf", 10.0), None);
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    let before = h.state().state.history.done_len();
    h.get_by_role_and_label(Role::Button, "Use circle centres").click();
    h.run_steps(2);
    let st = &h.state().state;
    assert!(st.status.contains("two diameters (8.000 mm and 10.000 mm)"), "{}", st.status);
    assert!(st.status.contains(&profile.replace("plate", "mixed")), "{}", st.status);
    assert_eq!(st.history.done_len(), before);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Points").value().as_deref(), Some(""));
}

#[test]
fn stock_hole_pattern_refuses_in_plain_words_and_changes_nothing() {
    let mut shell = ShellUi::blank();
    rack(&mut shell.state, &[DRILL]);
    let mut h = page(shell);
    set(&mut h, Role::TextInput, "Points", "10, 10");
    let before = h.state().state.history.done_len();
    add(&mut h);
    let st = &h.state().state;
    assert_eq!(st.status, "Hole pattern not added: the active setup has no stock to start the holes on - set the stock first");
    assert!(!st.status.contains('"'), "no JSON key reaches the status line");
    assert_eq!(st.history.done_len(), before);

    let mut h = page(stocked(&[DRILL]));
    pick(&mut h, "Pattern", "Line");
    for bad in ["0", "2.5"] {
        set(&mut h, Role::TextInput, "Count", bad);
        assert!(h.get_by_role_and_label(Role::Button, ADD_HOLES).accesskit_node().is_disabled(), "a count of {bad} is refused");
        assert!(h.query_by_label_contains("No holes yet").is_some());
    }
}

#[test]
fn stock_hole_pattern_adds_in_a_read_only_project() {
    let mut shell = stocked(&[DRILL]);
    shell.state.project_read_only = true;
    let mut h = page(shell);
    set(&mut h, Role::TextInput, "Points", "10, 10; 20, 10");
    let before = h.state().state.history.done_len();
    add(&mut h);
    let st = &h.state().state;
    assert_eq!(st.history.done_len(), before + 1, "#3609: a read-only project takes changes: {}", st.status);
    assert!(near(&centres(&params(st, "Drill1"), "drill"), &[(10.0, 10.0), (20.0, 10.0)]));
}
