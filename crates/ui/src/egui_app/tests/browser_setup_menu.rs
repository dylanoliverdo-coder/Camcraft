//! What the menu of a setup row runs, and the runs that read the open page.
//! Gate map: covers ui::egui_app (browser_menu, setup_home::menu, tree_menu).
//! Provenance: our own tests; no vendor material.

use super::*;

/// Each entry of a setup's menu acts on the setup that was clicked. What the
/// engine can only do for the whole document says "the program".
#[test]
fn the_menu_of_a_setup_acts_on_that_setup() {
    let mut h = shell_harness();
    h.run_steps(3);
    super::pane_fold::make_stale(&mut h);
    let state = &mut h.state_mut().state;
    let first = camcraft_app::setup::active(&state.world);
    state.run(CommandKind::AddSetup { carry: true });
    let names = camcraft_app::setup::names(&state.world);
    let (one, two) = (first.unwrap_or_else(|| names[0].clone()), names[names.len() - 1].clone());
    assert_ne!(one, two);
    let items = |state: &State, name: &str| {
        let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Setup(s) if s == name));
        (browser_menu::items(state, &leaves, ix), leaves, ix)
    };
    let find = |items: &[solidcraft_ui_kit::menu::Item], label: &str| items.iter().find(|i| i.label == label).cloned().unwrap_or_else(|| panic!("{label:?} in {:?}", labels(items)));
    // The stale operation is in the first setup; the second is the active one.
    let (menu, leaves, ix) = items(state, &one);
    assert!(find(&menu, "Regenerate stale").enabled, "its own operation is stale");
    assert!(!find(&items(state, &two).0, "Regenerate stale").enabled, "the empty setup has none");
    for label in ["Regenerate the program", "Simulate the program", "Post the program\u{2026}"] {
        find(&menu, label);
    }
    state.pending.clear();
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &find(&menu, "Regenerate stale").id);
    assert!(matches!(state.pending.front(), Some(CommandKind::RegenerateSetup(Some(s))) if *s == one), "{:?}", state.pending);
    state.pending.clear();
    assert_eq!(crate::regenerate_actions::stale_elsewhere(state, Some(&two)), ["Contour1"], "a run of the other setup leaves it alone");

    // A copy of an operation of the first setup goes into the clicked one.
    state.copy_operation("Contour1");
    let (menu, leaves, ix) = items(state, &two);
    let paste = find(&find(&menu, "Add to the program").children, "Paste operation");
    browser_menu::pick(&egui::Context::default(), state, &leaves, ix, &paste.id);
    let into = state.pending.iter().find_map(|c| match c.act() { CommandKind::PasteOperation { operation, .. } => Some(operation.setup.clone()), _ => None });
    assert_eq!(into, Some(Some(two)), "{:?}", state.pending);
}

/// Simulate reads the document at the press, so the
/// open page's edits go first, one undo step. Post and the two Regenerate
/// commands take them when they run (`op_draft_tests`).
#[test]
fn a_run_applies_the_edits_of_the_open_page_first() {
    type Run = fn(&mut State);
    let runs: [(&str, Run); 2] = [
        ("simulate", |st| panes::run_cmd(Cmd::Simulate, st)),
        ("simulate from here", |st| pick_op(st, "Contour1", "Simulate from here")),
    ];
    for (what, run) in runs {
        let mut h = shell_harness();
        h.run_steps(3);
        let state = &mut h.state_mut().state;
        assert_eq!(state.pane_target(), UiTarget::Operation("Contour1".into()));
        state.pending.clear();
        run(state);
        assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::EditOperationPage { .. })), "{what}: no edit, no command");
        state.pending.clear();
        state.sim = None;
        let depth = |st: &mut State, v: f64| {
            let camcraft_app::operation::OpParams::Contour { bottom_z, .. } = &mut st.op_ui.params else { panic!("a contour") };
            *bottom_z = camcraft_app::operation::Height::fixed(v);
        };
        depth(state, 29.5);
        run(state);
        assert!(matches!(state.pending.front(), Some(CommandKind::EditOperationPage { name, .. }) if name == "Contour1"), "{what}: {:?}", state.pending.front());
        // Edits that the document refuses: the run does not start.
        state.pending.clear();
        state.sim = None;
        depth(state, f64::NAN);
        run(state);
        assert!(state.pending.is_empty() && state.sim.is_none(), "{what}: {:?}", state.pending);
        assert!(state.status.contains("the edits of Contour1 are not applied"), "{what}: {}", state.status);
    }
}

/// "Simulate from here" never plays a path of older numbers: the edits of the page are
/// applied, the new path is generated, and then it plays from that operation, here
/// the second one.
#[test]
fn simulate_from_here_waits_for_the_new_path() {
    let mut h = shell_harness();
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    crate::actions::copy_operation(state, "Contour1");
    crate::actions::paste_operation(state);
    state.pending.push_back(CommandKind::GenerateOperation("Contour1 Copy".into()));
    state.drain_actions();
    state.settle();
    crate::actions::target(state, UiTarget::Operation("Contour1 Copy".into()));
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    assert_eq!(state.op_ui.name, "Contour1 Copy", "the input state");
    let camcraft_app::operation::OpParams::Contour { bottom_z, .. } = &mut state.op_ui.params else { panic!("a contour") };
    *bottom_z = camcraft_app::operation::Height::fixed(29.0);
    pick_op(state, "Contour1 Copy", "Simulate from here");
    assert!(state.sim.is_none() && state.op_page.from.as_deref() == Some("Contour1 Copy"), "it waits: {}", *state.status);
    for _ in 0..200 {
        h.state_mut().state.settle();
        h.run_steps(1);
        if h.state().state.sim.is_some() {
            break;
        }
    }
    let state = &mut h.state_mut().state;
    let e = model::find_by_name(&state.world, "Contour1 Copy").expect("there");
    assert_eq!(camcraft_app::operation::status_of(&state.world, &e), camcraft_app::operation::OpStatus::Ok);
    let sim = state.sim.expect("it plays");
    assert!(sim.playing && state.op_page.from.is_none(), "{}", *state.status);
    let script = crate::egui_app::shell::cached_script(state);
    let starts = crate::egui_app::sim_steps::cached_op_starts(state);
    // The clock can be some frames past the start.
    let now = starts.as_slice().iter().rfind(|(_, t)| *t <= sim.t + 1e-6).and_then(|(op, _)| script.op_name(*op));
    assert_eq!(now, Some("Contour1 Copy"), "from its start, not from the start of the program");
}

/// Two setups with the same tool: each has its own row for it, so a click, the cursor
/// and the menu button are of the one that was pointed at.
#[test]
fn the_rows_of_one_tool_in_two_setups_have_their_own_ids() {
    let mut sh = ShellUi::seeded();
    let state = &mut sh.state;
    // A tool that no operation uses is in the table of each setup without an operation.
    let (_, spare) = camcraft_app::tools::catalog().into_iter().next().expect("a tool");
    state.run(CommandKind::AddTool { name: "Spare".into(), tool: spare });
    for _ in 0..2 {
        state.run(CommandKind::AddSetup { carry: false });
    }
    let (rows, leaves) = crate::egui_app::panes::browser_rows(state);
    let keys: Vec<String> = rows.iter().zip(&leaves).filter(|(_, l)| matches!(l, Leaf::Tool(..))).map(|(r, l)| crate::egui_app::browser_kit::leaf_key(l, &r.label)).collect();
    let mut one = keys.clone();
    one.sort();
    one.dedup();
    assert!(keys.len() >= 2 && one.len() == keys.len(), "{keys:?}");
}

/// The rows of a setup's menu, from the "..." button of its page and from its Browser
/// row: the same rows in the same order, and none of them opens a window to make a setup.
#[test]
fn the_menu_of_a_setup_has_these_rows_in_this_order_from_both_places() {
    let mut h = shell_harness();
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    state.run(CommandKind::AddSetup { carry: true });
    let name = camcraft_app::setup::active(&state.world).expect("an active setup");
    let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Setup(s) if *s == name));
    let rows = |items: &[solidcraft_ui_kit::menu::Item]| -> Vec<String> { items.iter().filter(|i| !i.is_sep()).map(|i| i.label.clone()).collect() };
    let page = rows(&crate::egui_app::setup_home::menu::items(state, Some(&name)));
    let browser = rows(&browser_menu::items(state, &leaves, ix));
    let expected = [
        "New setup",
        "New setup with this stock and work zero",
        "Regenerate stale",
        "Regenerate the program",
        "Simulate the program",
        "Post the program\u{2026}",
        "Export setup sheets\u{2026}",
        "Machine\u{2026}",
        "Post process\u{2026}",
        "Add to the program",
        "Workholding",
        "Stock and work zero",
        "Delete setup",
    ];
    assert_eq!(page, expected, "the \"...\" button of the page");
    assert_eq!(browser, expected, "the Browser row");
}

#[derive(Clone, Copy, Debug)]
enum Start {
    SetupPage,
    OperationPage,
    Nothing,
}

#[derive(Clone, Copy, Debug)]
enum Door {
    PageMenu,
    BrowserMenu,
    Ribbon,
}

const NEW_ROWS: [&str; 2] = ["New setup", "New setup with this stock and work zero"];

/// A shell with one named setup, `start` open, and `edit` run on it; then the row `row` of the
/// setup menu (or the ribbon button) is pressed and the frames run. Returns the shell, the setup
/// names before, and the depth of the history before.
fn press_new_setup(start: Start, door: Door, row: &str, edit: impl FnOnce(&mut State)) -> (Harness<'static, ShellUi>, Vec<String>, usize, String) {
    let mut h = shell_harness();
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    state.run(CommandKind::AddSetup { carry: false });
    let one = camcraft_app::setup::active(&state.world).expect("an active setup");
    match start {
        Start::SetupPage => crate::actions::target(state, UiTarget::SetupNode(one.clone(), crate::state::SetupPage::Settings)),
        Start::OperationPage => crate::actions::target(state, UiTarget::Operation("Contour1".into())),
        Start::Nothing => crate::actions::target(state, UiTarget::None),
    }
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    edit(state);
    let before = camcraft_app::setup::names(&state.world);
    let depth = state.history.done_len();
    let ctx = egui::Context::default();
    let id = crate::egui_app::setup_home::menu::items(state, Some(&one)).into_iter().find(|i| i.label == row).expect("the row").id;
    match door {
        Door::PageMenu => crate::egui_app::setup_home::menu::pick(&ctx, state, Some(&one), &id),
        Door::BrowserMenu => {
            let (leaves, ix) = row_of(state, |l| matches!(l, Leaf::Setup(s) if *s == one));
            browser_menu::pick(&ctx, state, &leaves, ix, &id);
        }
        Door::Ribbon => panes::run_cmd(Cmd::Setups, state),
    }
    h.state_mut().state.drain_actions();
    let said = h.state().state.feedback.as_ref().map(|(_, words)| words.clone()).unwrap_or_default();
    h.run_steps(4);
    (h, before, depth, said)
}

/// "New setup" and "New setup with this stock and work zero" make the setup and open its page,
/// from the page of a setup, from the page of an operation and with nothing open; from the
/// page menu, from the Browser and (the first row) from the ribbon. It is one undo step, and the
/// window is not left on the page of a setup that is gone.
#[test]
fn new_setup_makes_the_setup_opens_its_page_and_undoes_in_one_step() {
    for start in [Start::SetupPage, Start::OperationPage, Start::Nothing] {
        for door in [Door::PageMenu, Door::BrowserMenu, Door::Ribbon] {
            for row in NEW_ROWS {
                if matches!(door, Door::Ribbon) && row != NEW_ROWS[0] {
                    continue;
                }
                let what = format!("{start:?} {door:?} {row}");
                let (mut h, before, depth, _) = press_new_setup(start, door, row, |_| {});
                let state = &mut h.state_mut().state;
                let after = camcraft_app::setup::names(&state.world);
                assert_eq!(after.len(), before.len() + 1, "{what}: {after:?}");
                let new = camcraft_app::setup::active(&state.world).expect("the new setup is active");
                assert!(!before.contains(&new), "{what}: the new setup is the active one");
                assert_eq!(state.pane_target(), UiTarget::SetupNode(new, crate::state::SetupPage::Settings), "{what}: its page is open");
                assert_eq!(state.history.done_len(), depth + 1, "{what}: one step");
                crate::actions::undo(state);
                h.run_steps(4);
                let state = &h.state().state;
                assert_eq!(camcraft_app::setup::names(&state.world), before, "{what}: one undo takes it back");
                if let UiTarget::SetupNode(n, _) = state.pane_target() {
                    assert!(before.contains(&n), "{what}: the page is of a setup that is gone: {n}");
                }
            }
        }
    }
}

/// An edit of an operation page that is not applied yet is applied before the setup is made
/// (so the undo of the setup is one step and takes the setup only), or the setup is not made and
/// the page says why. The page menu, the Browser and the ribbon do the same.
#[test]
fn new_setup_from_an_operation_page_applies_its_edits_first_from_each_door() {
    use camcraft_app::operation::{Height, OpParams};
    use std::ops::Not;
    let bottom = |state: &State| {
        let e = model::find_by_name(&state.world, "Contour1").expect("there");
        match model::operation_of(&state.world, &e).expect("operation").params {
            OpParams::Contour { bottom_z, .. } => bottom_z,
            _ => panic!("a contour"),
        }
    };
    let edit = |v: f64| move |st: &mut State| {
        let OpParams::Contour { bottom_z, .. } = &mut st.op_ui.params else { panic!("a contour") };
        *bottom_z = Height::fixed(v);
    };
    for door in [Door::PageMenu, Door::BrowserMenu, Door::Ribbon] {
        let what = format!("{door:?}");
        // A good edit: it lands, then the setup; one undo takes the setup only.
        let (mut h, before, _, _) = press_new_setup(Start::OperationPage, door, NEW_ROWS[0], edit(29.5));
        let state = &mut h.state_mut().state;
        assert_eq!(bottom(state), Height::fixed(29.5), "{what}: the edit is in the document");
        assert_eq!(camcraft_app::setup::names(&state.world).len(), before.len() + 1, "{what}");
        crate::actions::undo(state);
        h.run_steps(4);
        let state = &h.state().state;
        assert_eq!(camcraft_app::setup::names(&state.world), before, "{what}: the first undo takes the setup");
        assert_eq!(bottom(state), Height::fixed(29.5), "{what}: and not the edit");
        // An edit that the document refuses: nothing is made, the page stays and says why.
        let (h, before, depth, said) = press_new_setup(Start::OperationPage, door, NEW_ROWS[0], edit(f64::NAN));
        let state = &h.state().state;
        assert_eq!(camcraft_app::setup::names(&state.world), before, "{what}: no setup");
        assert_eq!(state.history.done_len(), depth, "{what}: no step");
        assert_eq!(state.pane_target(), UiTarget::Operation("Contour1".into()), "{what}: the page stays");
        let OpParams::Contour { bottom_z: typed, .. } = &state.op_ui.params else { panic!("a contour") };
        assert!(format!("{typed:?}").contains("NaN"), "{what}: what was typed stays on the page, not applied: {typed:?}");
        assert!(format!("{:?}", bottom(state)).contains("NaN").not(), "{what}: the document did not take it");
        let _ = said;
    }
}
