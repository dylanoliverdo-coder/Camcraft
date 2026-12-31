//! The feeds page of a new operation: the quiet line, the warning where the tool has no values for the
//! material, its two buttons, the one row in Issues for each tool, and the list of the Stock page.
//! Structural only: no golden PNG. Provenance: our own shell harness tests over the app's words.

use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::super::feeds_another_kind::mcp;
use super::super::feeds_typed_again::Page;
use super::super::*;
use super::{NEW, document, feeds, page, settle};
use crate::state::State;

/// While another tool waits for Apply, the page has no suggestion of the one of before.
#[test]
fn a_tool_that_waits_for_apply_has_no_warning() {
    let mut st = document();
    let tool = model::find_by_name(&st.world, "MILL").and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
    st.run(CommandKind::AddTool { name: "HSS".into(), tool: Tool { rpm: 1000.0, feed: 100.0, tool_material: Some(ToolMaterial::Hss), cutting: Vec::new(), ..tool } });
    let mut h = page(st);
    assert!(h.query_by_label_contains("\u{26a0}").is_some());
    h.state_mut().put_tool_in_draft("HSS");
    h.run_steps(3);
    assert!(h.query_by_label_contains("\u{26a0}").is_none() && h.query_by_label("Use suggestion").is_none(), "nothing speaks for HSS yet");
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    settle(&mut h);
    let s = camcraft_app::cutting::suggest(&h.state().world, "P").expect("a suggestion");
    assert!(h.query_by_label_contains(&format!("HSS has no values for mild steel. It runs S1000 F100. Suggested: S{:.0} F{:.0}.", s.rpm, s.feed)).is_some());
}

#[test]
fn the_page_warns_and_its_two_buttons_do_what_they_say() {
    for (button, tool_moves) in [("Use suggestion", false), ("Save in the tool", true)] {
        let mut h = page(document());
        assert!(h.query_by_role_and_label(Role::ComboBox, "Tool material").is_none(), "the tool library states it");
        let tool = |h: &Page| model::find_by_name(&h.state().world, "MILL").and_then(|e| model::tool_of(&h.state().world, &e)).expect("tool");
        let before = tool(&h);
        assert!(h.query_by_label("Mild steel \u{b7} general values of the tool").is_some());
        let s = camcraft_app::cutting::suggest(&h.state().world, "P").expect("a suggestion");
        let words = format!("\u{26a0} MILL has no values for mild steel. It runs S4000 F400. Suggested: S{:.0} F{:.0}.", s.rpm, s.feed);
        assert!(h.query_by_label(&words).is_some(), "{words}");
        assert_eq!(h.query_all_by_label(button).count(), 1, "{button}: one time on the page");
        h.get_by_role_and_label(Role::Button, button).click();
        h.run_steps(2);
        settle(&mut h);
        // The row alone runs at most the start value; the suggestion in the operation is given.
        let runs = if tool_moves { (s.feed.min(1200.0), 1200.0) } else { (s.feed, 400.0) };
        assert_eq!((feeds(h.state(), "P").1.0, feeds(h.state(), "Q").1.0), runs, "{button}: {}", *h.state().status);
        let said = if tool_moves { format!("S{:.0} F{:.0} saved in MILL for Mild steel", s.rpm, s.feed) } else { format!("P runs the suggestion S{:.0} F{:.0}. MILL keeps its values", s.rpm, s.feed) };
        assert_eq!((h.state().status.as_str(), tool(&h) != before, (tool(&h).rpm, tool(&h).feed)), (said.as_str(), tool_moves, (before.rpm, before.feed)), "{button}");
        assert!(h.get_by_role_and_label(Role::Button, button).accesskit_node().is_disabled(), "{button}: it is done");
        assert!(h.query_by_label_contains("\u{26a0}").is_none(), "{button}: nothing is left to do, so no warning");
        let st = h.state_mut();
        assert!(st.history.undo(&st.world));
        assert_eq!((feeds(h.state(), "P"), tool(&h)), (NEW, before), "{button}: one undo step");
    }
}

#[test]
fn a_tool_with_a_row_for_the_material_has_no_warning_and_issues_has_one_row_for_a_tool() {
    let mut st = document();
    let rows = |st: &State| crate::egui_app::issues_card::rows::collect(st).into_iter().filter(|r| r.cause.contains("has no values for")).collect::<Vec<_>>();
    let found = rows(&st);
    assert_eq!(found.len(), 1, "one tool, two operations");
    assert!(found[0].cause.starts_with("MILL has no values for mild steel.\nOperations: ") && found[0].cause.matches("Pocket").count() + found[0].cause.matches(", ").count() >= 1, "{}", found[0].cause);
    mcp(&mut st, "set_stock_material", json!({ "material": "brass" }));
    assert!(rows(&st).is_empty());
    let h = page(st);
    assert!(h.query_by_label("Brass \u{b7} values from the tool").is_some());
    assert!(h.query_by_label_contains("\u{26a0}").is_none());
}

/// The list has the materials only. A material of the document shows in the field with that word,
/// and a pick of the same one is a pick for the stock. Nothing changes without a pick.
#[test]
fn the_list_has_materials_and_the_field_names_the_document() {
    use camcraft_app::commands::{SetStock, SetWorkMaterial};
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    let stock = SetStock::new(&st.world, camcraft_app::stock::StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock");
    st.history.execute(&st.world, stock);
    st.ui_target = UiTarget::Stock;
    st.doc_version += 1;
    let field = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(Role::ComboBox, "Workpiece material").value().unwrap_or_default();
    let own = |h: &Harness<'static, ShellUi>| {
        let w = &h.state().state.world;
        camcraft_app::stock_material::of_setup(w, camcraft_app::setup::active(w).as_deref())
    };
    h.run_steps(3);
    assert_eq!((field(&h).as_str(), own(&h)), ("Not stated", None));
    let st = &mut h.state_mut().state;
    st.history.execute(&st.world, SetWorkMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("document"));
    st.doc_version += 1;
    h.run_steps(5);
    assert_eq!((field(&h).as_str(), own(&h)), ("Mild steel (document)", None));
    h.get_by_role_and_label(Role::ComboBox, "Workpiece material").click();
    h.run_steps(3);
    let entries = |h: &Harness<'static, ShellUi>, label: &str| h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(label)).count();
    assert_eq!((entries(&h, "Brass") > 0, entries(&h, "As the document"), entries(&h, "Not stated")), (true, 0, 0));
    h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Mild steel")).last().expect("the entry").click();
    h.run_steps(3);
    assert_eq!((field(&h).as_str(), own(&h)), ("Mild steel", Some(WorkMaterial::MildSteel)));
}

/// The list of a stock without a material is as wide as that of one with it, and shows each material.
#[test]
fn the_list_of_a_stock_without_a_material_has_the_width_and_the_whole_list() {
    use camcraft_app::commands::SetStock;
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    let stock = SetStock::new(&st.world, camcraft_app::stock::StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock");
    st.history.execute(&st.world, stock);
    st.ui_target = UiTarget::Stock;
    st.doc_version += 1;
    h.run_steps(5);
    let field = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(Role::ComboBox, "Workpiece material").rect();
    let without = field(&h);
    h.get_by_role_and_label(Role::ComboBox, "Workpiece material").click();
    h.run_steps(5);
    let screen = h.ctx.content_rect();
    // An entry that needs a scroll is outside the window of the list.
    let lists: Vec<egui::Rect> = h.ctx.memory(|m| m.layer_ids().filter(|l| l.order == egui::Order::Foreground).filter_map(|l| m.area_rect(l.id)).collect());
    for m in WorkMaterial::ALL {
        let entry = h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(m.label())).last().expect("an entry").rect();
        assert!(screen.contains_rect(entry) && lists.iter().any(|r| r.contains_rect(entry)), "{}: {entry:?} in {lists:?}", m.label());
    }
    h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Brass")).last().expect("Brass").click();
    h.run_steps(5);
    let with = field(&h);
    assert!((without.width() - with.width()).abs() < 1.5, "{without:?} and {with:?}");
}

/// The window states the material on the Stock page alone, so no text of it sends the user to the document.
#[test]
fn without_a_material_the_page_names_the_stock_page_alone() {
    let mut st = document();
    mcp(&mut st, "set_stock_material", json!({ "material": null }));
    let h = page(st);
    assert!(h.query_by_label("No suggestion: no workpiece material is stated - state it on the Stock page").is_some());
    assert!(h.query_by_label_contains("or the document").is_none());
}

/// "Save in the tool" does what the tool library does when the user types the suggested speed and feed in the
/// row of the material and applies it: one document and one set of words, or one refusal.
#[test]
fn save_in_the_tool_is_the_typed_row_of_the_library() {
    use crate::egui_app::tool_library_dialog::{leave, recipes_fill, recipes_held};
    type Change = fn(&mut State);
    // P is in a setup without a machine. The setup that is open has a slow one, and it holds each row.
    let slow = |st: &mut State| {
        // The first setup takes the stock that is there.
        for name in ["ONE", "SLOW"] {
            mcp(st, "add_setup", json!({ "name": name }));
            if let Ok(c) = camcraft_app::commands::ActivateSetup::new(&st.world, Some(name)) {
                st.history.execute(&st.world, c);
            }
        }
        st.run(CommandKind::SetOperationSetup { name: "P".into(), setup: Some("ONE".into()) });
        assert_eq!(camcraft_app::setup::active(&st.world).as_deref(), Some("SLOW"));
        let p = model::find_by_name(&st.world, "P").and_then(|e| model::operation_of(&st.world, &e)).expect("P");
        assert_eq!(p.setup.as_deref(), Some("ONE"));
        mcp(st, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
        mcp(st, "set_stock_material", json!({ "material": "mild_steel" }));
        let m = camcraft_app::machine::Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: Some(3000.0), ..Default::default() };
        st.history.execute(&st.world, camcraft_app::commands::SetSetupMachine::new(&st.world, "SLOW", Some(("m.mch".into(), Some(m)))).expect("machine"));
    };
    let given: Change = |st| for name in ["P", "Q"] { mcp(st, "edit_operation", json!({ "name": name, "params": { "feed": 200.0 } })) };
    let cases: [(&str, Change, bool); 8] = [
        ("no row", |_| {}, true),
        ("a row with steps", |st| mcp(st, "edit_tool", json!({ "name": "MILL", "patch": { "cutting_data": [{ "material": "mild_steel", "rpm": 2000.0, "feed": 150.0, "stepdown": 1.5 }] } })), true),
        ("the chip load limit of the maker", |st| mcp(st, "edit_tool", json!({ "name": "MILL", "patch": { "max_chip_load": 0.03 } })), false),
        ("a given feed", given, true),
        ("a suppressed operation", |st| st.run(CommandKind::SuppressOperation { name: "Q".into(), suppressed: true }), true),
        ("a material of the document", |st| mcp(st, "set_work_material", json!({ "material": "brass" })), true),
        // The stored F1200 is over the chip load limit of the material at S3000.
        ("a slower machine", |_| {}, false),
        ("a slower machine, and given feeds", given, true),
    ];
    for (what, change, lands) in cases {
        let [mut ours, mut typed] = [document(), document()];
        for st in [&mut ours, &mut typed] {
            change(st);
            if what.starts_with("a slower") {
                slow(st);
            }
        }
        let before = camcraft_app::project::save_text(&ours.world).expect("save");
        let s = camcraft_app::cutting::suggest(&ours.world, "P").expect("a suggestion");
        ours.run(CommandKind::UseSuggestion("P".into(), true));
        typed.open_tool_in_library("MILL");
        let refused = typed.with_library_draft(|st, _| {
            recipes_fill::add_material(&mut st.tool_ui, s.material);
            let why = recipes_held::entered_feed(s.rpm, s.feed, st.tool_ui.flutes, recipes_held::limits_of(&st.world, &st.tool_ui));
            if why.is_none() {
                let row = st.tool_ui.cutting.iter_mut().find(|r| r.material == Some(s.material)).expect("the row");
                (row.rpm, row.feed) = (s.rpm, s.feed);
            }
            why
        });
        let refused = refused.expect("the editor");
        if refused.is_none() {
            leave::apply_with(&mut typed, Vec::new());
            typed.drain_actions();
        }
        let save = |st: &State| camcraft_app::project::save_text(&st.world).expect("save");
        assert_eq!(save(&ours) != before, lands, "{what}: {}", *ours.status);
        if lands {
            assert_eq!(save(&ours), save(&typed), "{what}: one document");
            let hold = typed.status.to_string();
            assert!(hold.ends_with(" updated") || ours.status.ends_with(&hold), "{what}: {} and {hold}", *ours.status);
            // What is saved, and not what was suggested.
            let speed = if what.starts_with("a slower") { 3000.0 } else { s.rpm };
            assert_eq!(speed < s.rpm, what.starts_with("a slower"), "{what}: S{:.0}", s.rpm);
            assert!(ours.status.starts_with(&format!("S{speed:.0} F{:.0} saved in MILL for Mild steel", s.feed)), "{what}: {}", *ours.status);
            assert!(ours.history.undo(&ours.world) && save(&ours) == before, "{what}: one undo step");
        } else {
            let why = refused.unwrap_or_else(|| typed.status.to_string());
            assert!(ours.status.contains(why.as_str()), "{what}: {} and {why}", *ours.status);
        }
    }
}

/// While the library has edits of the tool that are not applied, the two buttons wait: an edit of the tool would
/// put the draft away. A new tool that is typed there stays too when the warning opens a tool.
#[test]
fn a_draft_in_the_tool_library_is_not_lost() {
    let mut st = document();
    st.open_tool_in_library("MILL");
    st.with_library_draft(|st, _| st.tool_ui.feed = 333.0);
    let h = page(st);
    for button in ["Use suggestion", "Save in the tool"] {
        assert!(h.get_by_role_and_label(Role::Button, button).accesskit_node().is_disabled(), "{button}");
    }
    assert_eq!(h.state().tool_library.as_ref().and_then(|v| v.editor.as_ref()).map(|e| e.draft.feed), Some(333.0));
}

/// The speed of the operation shows that of the tool until one is typed. The same number typed there is its own
/// speed, "Clear" gives it back, and the field keeps its left edge.
#[test]
fn the_operation_speed_shows_the_speed_of_the_tool() {
    let mut h = page(document());
    let field = |h: &Page| {
        let n = h.get_by_role_and_label(Role::SpinButton, "Operation spindle speed");
        (n.accesskit_node().value().unwrap_or_default(), n.rect().left())
    };
    let (shown, at) = field(&h);
    assert_eq!(shown, "4000 rpm (tool)");
    let f = h.get_by_role_and_label(Role::SpinButton, "Operation spindle speed");
    f.focus();
    f.type_text("4000");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!((h.state().op_ui.spindle_rpm, field(&h)), (Some(4000.0), ("4000 rpm".to_owned(), at)));
    h.get_by_role_and_label(Role::Button, "Clear").click();
    h.run_steps(3);
    assert_eq!((h.state().op_ui.spindle_rpm, field(&h)), (None, (shown, at)));
}
