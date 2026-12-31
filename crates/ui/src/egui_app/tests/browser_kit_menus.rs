//! #5952 part 2: the Browser row menus are the kit's `NodeMenu::Items`.
//! The items keep the old menus' rows, order and disabled states; a pick
//! queues the same undoable command; a retype and Stop using as fixture are
//! submenus with one confirming child, and Enter on a fresh menu never
//! answers a decision. #7697: a tool row has no menu any more - the tool
//! library window deletes a document tool - so the tool's Delete tests live
//! in `tests::tool_library_delete_tool`.
//! Gate map: covers ui::egui_app::browser_menu, tree_menu, fixture_menu.
//! Provenance: our own tests over the SolidCraft kit's Browser menus.

use std::collections::HashMap;

use super::*;
use crate::egui_app::browser_menu;
use crate::egui_app::browser_tree::Leaf;

#[path = "browser_setup_menu.rs"]
mod setup_menu;

fn row_of(state: &State, want: impl Fn(&Leaf) -> bool) -> (Vec<Leaf>, usize) {
    let (_, leaves) = panes::browser_rows(state);
    let ix = leaves.iter().position(want).expect("the row stands in the tree");
    (leaves, ix)
}

fn labels(items: &[solidcraft_ui_kit::menu::Item]) -> Vec<String> {
    items.iter().map(|i| i.label.clone()).collect()
}

/// A shell with a setup and "Block" tagged as its fixture: the live
/// decision row that the keyboard laws below are pinned on (#7697: the
/// tool's Delete was the other one).
fn tagged_fixture() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::TagFixture { name: "Block".into(), setup: None });
    h.run_steps(3);
    h
}

#[test]
fn the_operation_menu_has_the_daily_actions_in_order() {
    let h = shell_harness();
    let state = &h.state().state;
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Op(n) if n == "Contour1"));
    let items = browser_menu::items(state, &leaves, ix);
    let verbs: Vec<String> = items.iter().filter(|i| !i.is_sep()).map(|i| i.label.clone()).collect();
    assert_eq!(
        verbs,
        [
            "Edit", "Generate", "Simulate from here", "Duplicate", "Suppress", "Rename", "Change kind…", "Move up", "Move down", "More", "Delete",
        ]
    );
    let by = |label: &str| items.iter().find(|i| i.label == label).expect(label);
    assert_eq!((by("Edit").shortcut.as_str(), by("Rename").shortcut.as_str()), ("Enter", "F2"));
    assert_eq!(by("Generate").shortcut, panes::table::key_hint(Cmd::Run).expect("a key"));
    assert_eq!(by("Delete").shortcut, panes::table::key_hint(Cmd::Delete).expect("a key"));
    assert!(by("Duplicate").shortcut.is_empty(), "no key does it, so none is shown");
    assert!(by("Delete").enabled && by("Delete").danger && by("Delete").children.is_empty());
    for one in ["Move up", "Move down"] {
        assert!(!by(one).enabled && by(one).tip.is_some(), "the only operation has no place to go, and says so");
    }
    // What a job needs now and then is one step away.
    let more = &by("More").children;
    assert_eq!(
        more.iter().filter(|i| !i.is_sep()).map(|i| i.label.as_str()).collect::<Vec<_>>(),
        [
            "Copy operation", "Paste operation", "Save as Cut Recipe", "Clear toolpath", "After: continue (click to change)", "Add pause (M0) after",
            "Add go home after", "Add optional stop (M1) after",
        ]
    );
    assert!(!more[1].enabled, "nothing copied: Paste is dark");
    let kinds = &by("Change kind…").children;
    let current = kinds.iter().find(|i| i.label.ends_with("(current)")).expect("the current kind is listed");
    assert!(!current.enabled, "the current kind is dark");
    let face = kinds.iter().find(|i| i.label == "Face" && !i.is_heading()).expect("Face");
    assert!(face.enabled && face.children.len() == 2, "a kind row is a submenu: Cancel, then the confirming child");
    assert_eq!(face.children[0].label, "Cancel");
    assert_eq!(face.children[1].label, "Confirm change to Face");
}

/// Pick `label` of the menu of `op` (also inside a submenu).
pub(super) fn pick_op(state: &mut State, op: &str, label: &str) {
    fn walk(items: &[solidcraft_ui_kit::menu::Item], label: &str) -> Option<String> {
        items.iter().find_map(|i| if i.label == label && i.children.is_empty() { Some(i.id.clone()) } else { walk(&i.children, label) })
    }
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Op(n) if n == op));
    let id = walk(&browser_menu::items(state, &leaves, ix), label).unwrap_or_else(|| panic!("no {label}"));
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &id);
}

fn order(state: &State) -> Vec<String> {
    let (_, leaves) = panes::browser_rows(state);
    leaves.into_iter().filter_map(|l| if let Leaf::Op(n) = l { Some(n) } else { None }).collect()
}

/// Duplicate, Move up and Move down are one undo step each, and Duplicate
/// leaves the clipboard of the user alone.
#[test]
fn duplicate_and_move_are_one_undo_step_each() {
    let mut h = shell_harness();
    let state = &mut h.state_mut().state;
    pick_op(state, "Contour1", "Duplicate");
    state.drain_actions();
    assert_eq!(order(state), ["Contour1", "Contour1 Copy"]);
    assert!(state.operation_clipboard.is_none(), "nothing was copied by the user");
    let steps = state.history.done_len();
    pick_op(state, "Contour1 Copy", "Move up");
    state.drain_actions();
    assert_eq!(order(state), ["Contour1 Copy", "Contour1"]);
    assert_eq!(state.history.done_len(), steps + 1);
    pick_op(state, "Contour1 Copy", "Move down");
    state.drain_actions();
    assert_eq!(order(state), ["Contour1", "Contour1 Copy"]);
    state.run(CommandKind::Undo);
    assert_eq!(order(state), ["Contour1 Copy", "Contour1"], "undo takes one move back");
}

/// Edit opens the page and selects the row, Rename opens the name field, and
/// Generate queues the run: the menu works on the row, selected or not.
#[test]
fn edit_rename_and_generate_work_on_the_clicked_row() {
    let mut h = shell_harness();
    let state = &mut h.state_mut().state;
    crate::actions::target(state, UiTarget::Stock);
    state.run(CommandKind::Select(None));
    pick_op(state, "Contour1", "Generate");
    assert!(matches!(state.pending.front(), Some(CommandKind::GenerateOperationDraft(n)) if n == "Contour1"), "{:?}", state.pending);
    state.pending.clear();
    pick_op(state, "Contour1", "Edit");
    assert_eq!(state.pane_target(), UiTarget::Operation("Contour1".into()));
    pick_op(state, "Contour1", "Rename");
    assert_eq!(state.rename_draft.as_ref().map(|(n, _)| n.as_str()), Some("Contour1"));
}

/// "Simulate from here" puts the playhead at the start of the operation. It
/// is dark, with the reason, for one that is not in the program.
#[test]
fn simulate_from_here_starts_at_the_operation() {
    let mut h = shell_harness();
    h.run_steps(2);
    let state = &mut h.state_mut().state;
    let item = |state: &State| {
        let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Op(n) if n == "Contour1"));
        browser_menu::items(state, &leaves, ix).into_iter().find(|i| i.label == "Simulate from here").expect("the row")
    };
    assert!(item(state).enabled, "the seed has a toolpath");
    pick_op(state, "Contour1", "Simulate from here");
    let sim = state.sim.expect("the simulation opens");
    assert!(sim.playing);
    let script = crate::egui_app::shell::cached_script(state);
    let starts = crate::egui_app::sim_steps::cached_op_starts(state);
    assert_eq!(starts.op_at(sim.t).and_then(|op| script.op_name(op)), Some("Contour1"));
    state.sim = None;
    pick_op(state, "Contour1", "Suppress");
    state.drain_actions();
    let dark = item(state);
    assert!(!dark.enabled && dark.tip.as_deref().is_some_and(|t| t.contains("suppressed")), "{:?}", dark.tip);
}

/// The row under the pointer has a menu button; it opens the same menu as a
/// secondary click. Another row keeps the room for its name.
#[test]
fn the_dots_of_the_row_under_the_pointer_open_its_menu() {
    use crate::egui_app::browser_state::menu_label;
    let mut h = shell_harness();
    h.run_steps(3);
    let dots = menu_label("Contour1");
    assert!(h.query_by_label(&dots).is_none(), "no button without the pointer");
    let row = h.get_by_label("Browser: Contour1").rect();
    let eye = h.get_by_label("Hide Contour1").rect();
    h.hover_at(row.center());
    h.run_steps(4);
    assert!(h.query_by_label(&menu_label("Block")).is_none(), "one row at a time");
    assert_eq!(h.get_by_label("Hide Contour1").rect(), eye, "the eye stays where the hand goes to it");
    assert!(h.get_by_label(&dots).rect().right() <= eye.left() + 0.5, "beside the eye, never under it");
    let at = h.get_by_label(&dots).rect().center();
    button_at(&mut h, egui::PointerButton::Primary, at, true);
    button_at(&mut h, egui::PointerButton::Primary, at, false);
    h.run_steps(4);
    assert_eq!(h.state().state.tree_menu, Some(TreeMenuTarget::Operation("Contour1".into())));
    h.get_by_label("Suppress").click();
    h.run_steps(3);
    let w = &h.state().state.world;
    let op = model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("op");
    assert!(op.suppressed, "the pick ran");
}

#[test]
fn a_kind_runs_from_its_confirming_child_and_a_dark_paste_queues_nothing() {
    let mut h = shell_harness();
    let (leaves, ix) = row_of(&h.state().state, |l| matches!(l, Leaf::Op(n) if n == "Contour1"));
    let face = (camcraft_app::operation::OpType::Face as usize).to_string();
    let state = &mut h.state_mut().state;
    let items = browser_menu::items(state, &leaves, ix);
    let kinds = items.iter().find(|i| i.label == "Change kind…").expect("the kinds");
    let row = kinds.children.iter().find(|i| i.label == "Face" && !i.is_heading()).expect("the Face row");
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
fn the_model_and_fixtures_menus_keep_their_rows() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    let state = &h.state().state;
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Model(n) if n == "Block"));
    let items = browser_menu::items(state, &leaves, ix);
    assert_eq!(labels(&items)[..3], ["Model", "Duplicate model", "Fixture"]);
    assert!(items[3].label.starts_with("Use as fixture"), "{:?}", labels(&items));
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Setup(_)));
    let items = browser_menu::items(state, &leaves, ix);
    let holding = items.iter().find(|i| i.label == "Workholding").expect("the submenu");
    assert_eq!(labels(&holding.children)[0], "Import fixture…");
    assert!(holding.children.iter().all(|i| i.enabled), "outside the browser build every fixture row is live");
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
/// `Act::Menu`: a pick in the program menu of a setup activates that setup
/// itself, before it pastes or adds an entry.
#[test]
fn a_pick_on_a_setup_row_activates_that_setup() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Second".into()), datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Third".into()), datum_from: None });
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    let active = camcraft_app::setup::active(&state.world).unwrap_or_default();
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Setup(s) if *s != active));
    let Leaf::Setup(setup) = leaves[ix].clone() else { panic!("a setup row") };
    let items = browser_menu::items(state, &leaves, ix);
    let program = items.iter().find(|i| i.label == "Add to the program").expect("the submenu");
    let add = program.children.iter().find(|i| i.label == "Add pause (M0) after").expect("the add row").id.clone();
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
        label: "Contour1".into(), suffix: String::new(), subtitle: String::new(), kind: tree_rows::Kind::Op, icon: None, state: None, live: None, mark: None, selected: false, hidden: false, depth: 1,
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

/// Shift+F10 opens the row's menu from the keyboard; Enter on a fresh menu
/// never answers a decision. #7697: the tool's Delete left this menu (the
/// tool library window asks there), so the law is pinned on the fixture row.
#[test]
fn two_enters_on_a_fresh_decision_menu_run_nothing() {
    for open_with_right in [false, true] {
        let mut h = tagged_fixture();
        // A tagged model stands twice (its setup's Fixtures child and the
        // Models row); either row carries the same menu.
        h.get_all_by_label("Browser: Block").next().expect("a Block row").focus();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
        h.run_steps(3);
        assert!(h.state().state.tree_menu.is_some(), "the menu opened");
        h.key_press(if open_with_right { egui::Key::ArrowRight } else { egui::Key::Enter });
        h.run_steps(3);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let state = &h.state().state;
        assert!(camcraft_app::fixture::tagged(&state.world, None).iter().any(|(n, _)| n == "Block"), "Block is still a fixture");
        assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::UntagFixture(_))), "no UntagFixture was queued");
    }
}

/// The Confirm child is picked explicitly, by its name (not by index).
#[test]
fn the_confirm_child_answers_when_picked_by_name() {
    let mut h = tagged_fixture();
    let (leaves, ix) = row_of(&h.state().state, |l| matches!(l, Leaf::Model(n) if n == "Block"));
    let state = &mut h.state_mut().state;
    let items = browser_menu::items(state, &leaves, ix);
    let row = items.iter().find(|i| i.label == "Stop using as fixture").expect("the decision row");
    let confirm = row.children[1].clone();
    assert_eq!(confirm.label, "Confirm stop using Block as fixture", "the child names what it does");
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &confirm.id);
    assert!(
        state.pending.iter().any(|c| matches!(c, CommandKind::UntagFixture(_))),
        "the named child queues the undoable UntagFixture"
    );
    assert!(state.tree_menu.is_none());
}

/// The submenu's children are named for a screen reader: buttons, live.
#[test]
fn the_decision_children_have_accessible_names() {
    use egui_kittest::kittest::NodeT;
    let mut h = tagged_fixture();
    h.get_all_by_label("Browser: Block").next().expect("a Block row").click_secondary();
    h.run_steps(3);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Stop using as fixture").last().expect("the menu row").click();
    h.run_steps(3);
    for name in ["Cancel", "Confirm stop using Block as fixture"] {
        let node = h.get_by_role_and_label(egui::accesskit::Role::Button, name);
        assert!(!node.accesskit_node().is_disabled(), "{name} is live");
    }
}

/// A pick in the workholding menu of a setup activates that setup first, as in
/// its program menu (the kit can open the menu without `Act::Menu`).
#[test]
fn a_pick_on_a_fixtures_row_activates_that_setup() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Second".into()), datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Third".into()), datum_from: None });
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    let active = camcraft_app::setup::active(&state.world).unwrap_or_default();
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Setup(s) if *s != active));
    let Leaf::Setup(setup) = leaves[ix].clone() else { panic!("a setup row") };
    let items = browser_menu::items(state, &leaves, ix);
    let holding = items.iter().find(|i| i.label == "Workholding").expect("the submenu");
    let add = holding.children.iter().find(|i| i.label == "Add built-in vise\u{2026}").expect("a live fixture row").id.clone();
    state.pending.clear();
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &add);
    let order: Vec<_> = state.pending.iter().collect();
    assert!(matches!(order.first(), Some(CommandKind::ActivateSetup(Some(s))) if *s == setup), "activate first: {}", order.len());
    assert!(matches!(order.get(1), Some(CommandKind::BuiltinViseDialog(_))), "then the dialog");
}
