//! #5952 part 2: the Browser row menus are the kit's `NodeMenu::Items`.
//! The items keep the old menus' rows, order and disabled states; a pick
//! queues the same undoable command; a retype, a tool's Delete and Stop using
//! as fixture are submenus with one confirming child, and Enter on a fresh menu never answers a decision.
//! Gate map: covers ui::egui_app::browser_menu, tree_menu, fixture_menu.
//! Provenance: our own tests over the SolidCraft kit's Browser menus.

use std::collections::HashMap;

use super::*;
use crate::egui_app::browser_menu;
use crate::egui_app::browser_tree::Leaf;

fn row_of(state: &State, want: impl Fn(&Leaf) -> bool) -> (Vec<Leaf>, usize) {
    let (_, leaves) = panes::browser_rows(state);
    let ix = leaves.iter().position(want).expect("the row stands in the tree");
    (leaves, ix)
}

fn labels(items: &[solidcraft_ui_kit::menu::Item]) -> Vec<String> {
    items.iter().map(|i| i.label.clone()).collect()
}

#[test]
fn the_operation_menu_keeps_its_rows_order_and_dark_rows() {
    let h = shell_harness();
    let state = &h.state().state;
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Op(n) if n == "Contour1"));
    let items = browser_menu::items(state, &leaves, ix);
    assert_eq!(
        labels(&items)[..12],
        [
            "Operation",
            "Rename operation",
            "Copy operation",
            "Save as Cut Recipe",
            "Paste operation",
            "Clear toolpath",
            "Delete operation (undoable)",
            "Suppress operation",
            "After: continue (click to change)",
            "Add pause (M0) after",
            "Add go home after",
            "Add optional stop (M1) after",
        ]
    );
    assert!(items[0].is_heading(), "the first row names the menu and runs nothing");
    let by = |label: &str| items.iter().find(|i| i.label == label && !i.is_heading()).expect(label);
    assert!(!by("Paste operation").enabled, "nothing copied: Paste is dark");
    assert!(by("Delete operation (undoable)").enabled && by("Delete operation (undoable)").children.is_empty());
    let current = items.iter().find(|i| i.label.ends_with("(current)")).expect("the current kind is listed");
    assert!(!current.enabled, "the current kind is dark");
    let face = by("Face");
    assert!(face.enabled && face.children.len() == 2, "a kind row is a submenu: Cancel, then the confirming child");
    assert_eq!(face.children[0].label, "Cancel");
    assert_eq!(face.children[1].label, "Confirm change to Face");
}

#[test]
fn a_kind_runs_from_its_confirming_child_and_a_dark_paste_queues_nothing() {
    let mut h = shell_harness();
    let (leaves, ix) = row_of(&h.state().state, |l| matches!(l, Leaf::Op(n) if n == "Contour1"));
    let face = (camcraft_app::operation::OpType::Face as usize).to_string();
    let state = &mut h.state_mut().state;
    let items = browser_menu::items(state, &leaves, ix);
    let row = items.iter().find(|i| i.label == "Face" && !i.is_heading()).expect("the Face row");
    assert_eq!(row.children[1].id, face, "the confirming child carries the kind");
    let before = state.pending.len();
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, browser_menu::CANCEL);
    assert_eq!(state.pending.len(), before, "Cancel queues nothing");
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &face);
    assert!(state.pending.iter().any(|c| matches!(c, CommandKind::ChangeOperationKind { .. })), "the child queues ChangeOperationKind");
    assert!(state.tree_menu.is_none());
    let before = state.pending.len();
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &(usize::MAX - 4).to_string());
    assert_eq!(state.pending.len(), before, "a dark Paste queues nothing");
}

#[test]
fn a_tools_delete_is_a_submenu_with_a_confirming_child() {
    let mut h = shell_harness();
    let (leaves, ix) = row_of(&h.state().state, |l| matches!(l, Leaf::Tool(n) if n == "EM-0600-4FL"));
    let state = &mut h.state_mut().state;
    let items = browser_menu::items(state, &leaves, ix);
    assert_eq!(labels(&items), ["Tool", "Delete"]);
    assert_eq!(items[1].children.len(), 2, "Enter on Delete only opens its submenu");
    assert_eq!(items[1].children[0].label, "Cancel", "the child cursor starts on the harmless row");
    assert_eq!(items[1].children[1].label, "Confirm delete EM-0600-4FL");
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, browser_menu::CANCEL);
    assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_))), "Cancel deletes nothing");
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &items[1].children[1].id);
    assert!(state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_))), "the child queues the undoable DeleteTool");
}

#[test]
fn the_model_and_fixtures_menus_keep_their_rows() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    let state = &h.state().state;
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Model(n) if n == "Block"));
    let items = browser_menu::items(state, &leaves, ix);
    assert_eq!(labels(&items)[..3], ["Model", "Duplicate model", "Fixture"]);
    assert!(items[3].label.starts_with("Use as fixture"), "{:?}", labels(&items));
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Page(_, crate::state::SetupPage::Fixtures)));
    let items = browser_menu::items(state, &leaves, ix);
    assert_eq!(labels(&items)[0], "Fixtures");
    assert!(items.iter().skip(1).all(|i| i.enabled), "outside the browser build every fixture row is live");
}

/// Shift+F10 on a focused row opens the kit menu; 
#[test]
fn enter_on_a_fresh_tool_menu_deletes_nothing() {
    let mut h = shell_harness();
    h.run_steps(2);
    h.get_by_label("Browser: EM-0600-4FL").focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
    h.run_steps(3);
    assert!(h.state().state.tree_menu.is_some(), "Shift+F10 opens the row's menu from the keyboard");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let state = &h.state().state;
    assert!(model::find_by_name(&state.world, "EM-0600-4FL").is_some(), "Enter did not delete the tool");
    assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_))));
}

/// "Stop using as fixture" takes a workpiece out of the workholding and the
/// fixture collision check: it is the first live row of its menu, so it is a
/// submenu with a confirming child, like a tool's Delete.
#[test]
fn stop_using_as_fixture_is_a_submenu_with_a_confirming_child() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::TagFixture { name: "Block".into(), setup: None });
    h.run_steps(3);
    let (leaves, ix) = row_of(&h.state().state, |l| matches!(l, Leaf::Model(n) if n == "Block"));
    let state = &mut h.state_mut().state;
    let items = browser_menu::items(state, &leaves, ix);
    assert_eq!(labels(&items)[..2], ["Fixture", "Stop using as fixture"], "{:?}", labels(&items));
    assert_eq!(items[1].children.len(), 2);
    assert_eq!(items[1].children[0].label, "Cancel");
    assert_eq!(items[1].children[1].label, "Confirm stop using Block as fixture");
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, browser_menu::CANCEL);
    assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::UntagFixture(_))), "Cancel queues nothing");
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &items[1].children[1].id);
    assert!(state.pending.iter().any(|c| matches!(c, CommandKind::UntagFixture(_))), "the child queues the undoable UntagFixture");
}

/// The kit can open a menu on a press that is no click, which raises no
/// `Act::Menu`: a pick on a setup's Operations row activates that setup
/// itself, before it pastes or adds an entry.
#[test]
fn a_pick_on_a_setup_row_activates_that_setup() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Second".into()), datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Third".into()), datum_from: None });
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    let active = camcraft_app::setup::active(&state.world).unwrap_or_default();
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::SetupOps(s) if *s != active));
    let Leaf::SetupOps(setup) = leaves[ix].clone() else { panic!("an Operations row") };
    let items = browser_menu::items(state, &leaves, ix);
    let add = items.iter().find(|i| i.label == "Add pause (M0) after").expect("the add row").id.clone();
    state.pending.clear();
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &add);
    let order: Vec<_> = state.pending.iter().collect();
    assert!(matches!(order.first(), Some(CommandKind::ActivateSetup(Some(s))) if *s == setup), "activate first: {}", order.len());
    assert!(matches!(order.get(1), Some(CommandKind::ProgramEntry(_))), "then the add");
}

/// The old menus' narrow-window pin: a kit menu opened near the right edge
/// of a 170-point window stays inside it.
#[test]
fn a_kit_menu_near_the_right_edge_stays_inside_the_window() {
    use solidcraft_ui_kit::browser::BrowserState;
    let rows = vec![tree_rows::Row {
        label: "Contour1".into(), suffix: String::new(), kind: tree_rows::Kind::Op, icon: None, state: None, live: None, selected: false, hidden: false, depth: 1,
    }];
    let leaves = vec![Leaf::Op("Contour1".into())];
    let menus = |_: usize| {
        ["Rename operation", "Delete operation (undoable)", "Add optional stop (M1) after"]
            .iter()
            .enumerate()
            .map(|(k, t)| solidcraft_ui_kit::menu::Item::action(&k.to_string(), t, ""))
            .collect::<Vec<_>>()
    };
    let screen = Vec2::new(170.0, 480.0);
    let mut h = Harness::builder().with_size(screen).build_ui_state(
        move |ui, state: &mut BrowserState| {
            let _ = crate::egui_app::browser_kit::show_with_menus(ui, state, &rows, &leaves, &HashMap::new(), None, &menus);
        },
        BrowserState::default(),
    );
    h.run_steps(3);
    h.get_by_label("Browser: Contour1").click_secondary();
    h.run_steps(4);
    for label in ["Rename operation", "Add optional stop (M1) after"] {
        let r = h.get_by_label(label).rect();
        assert!(r.right() <= screen.x + 0.5 && r.left() >= -0.5, "{label} stays inside the window: {r:?}");
    }
}

/// The kit puts the child cursor on the first child of a submenu: Shift+F10,
/// Enter, Enter (and Right, Enter) must land on Cancel, never on Confirm.
#[test]
fn two_enters_on_a_fresh_decision_menu_run_nothing() {
    for open_with_right in [false, true] {
        let mut h = shell_harness();
        h.run_steps(2);
        h.get_by_label("Browser: EM-0600-4FL").focus();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
        h.run_steps(3);
        assert!(h.state().state.tree_menu.is_some(), "the menu opened");
        h.key_press(if open_with_right { egui::Key::ArrowRight } else { egui::Key::Enter });
        h.run_steps(3);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let state = &h.state().state;
        assert!(model::find_by_name(&state.world, "EM-0600-4FL").is_some(), "the tool stands");
        assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_))), "no DeleteTool was queued");
    }
}

/// The Confirm child is picked explicitly, by its name.
#[test]
fn the_confirm_child_deletes_when_picked_by_name() {
    let mut h = shell_harness();
    h.run_steps(2);
    h.get_by_label("Browser: EM-0600-4FL").click_secondary();
    h.run_steps(3);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Delete").last().expect("the menu Delete").click();
    h.run_steps(3);
    h.get_by_label("Confirm delete EM-0600-4FL").click();
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "EM-0600-4FL").is_none(), "the confirmed tool is deleted");
}

/// The submenu's children are named for a screen reader: buttons, live.
#[test]
fn the_decision_children_have_accessible_names() {
    use egui_kittest::kittest::NodeT;
    let mut h = shell_harness();
    h.run_steps(2);
    h.get_by_label("Browser: EM-0600-4FL").click_secondary();
    h.run_steps(3);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Delete").last().expect("the menu Delete").click();
    h.run_steps(3);
    for name in ["Cancel", "Confirm delete EM-0600-4FL"] {
        let node = h.get_by_role_and_label(egui::accesskit::Role::Button, name);
        assert!(!node.accesskit_node().is_disabled(), "{name} is live");
    }
}

/// A pick on a setup's Fixtures row activates that setup first, as on the
/// Operations row (the kit can open the menu without `Act::Menu`).
#[test]
fn a_pick_on_a_fixtures_row_activates_that_setup() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Second".into()), datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Third".into()), datum_from: None });
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    let active = camcraft_app::setup::active(&state.world).unwrap_or_default();
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Page(s, crate::state::SetupPage::Fixtures) if *s != active));
    let Leaf::Page(setup, _) = leaves[ix].clone() else { panic!("a Fixtures row") };
    let items = browser_menu::items(state, &leaves, ix);
    let add = items.iter().find(|i| i.label == "Add built-in vise\u{2026}").expect("a live fixture row").id.clone();
    state.pending.clear();
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &add);
    let order: Vec<_> = state.pending.iter().collect();
    assert!(matches!(order.first(), Some(CommandKind::ActivateSetup(Some(s))) if *s == setup), "activate first: {}", order.len());
    assert!(matches!(order.get(1), Some(CommandKind::BuiltinViseDialog(_))), "then the dialog");
}
