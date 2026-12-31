//! #343 in the browser, flow slice 9: each setup is a node with a radio (when
//! there is a choice) and its machine and post under its name; its operations
//! are its direct children. A document without setups has one node for its
//! implicit setup. The radio and a click on a row under the setup activate undoably, so
//! no editor ever edits a setup the node does not belong to; the row of the setup itself
//! opens its page and activates nothing; the machine and post verbs land on the active
//! setup's own mount when it has one.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;
use crate::state::SetupPage;
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use super::super::browser_pane;
use super::super::browser_tree::Leaf;

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

/// (label, depth, leaf) for every row.
fn tree(state: &State) -> Vec<(String, usize, Leaf)> {
    let (rows, leaves) = panes::browser_rows(state);
    rows.iter().zip(leaves).map(|(r, l)| (r.label.clone(), r.depth, l)).collect()
}

/// The labels of `setup`'s children, in order, from its node to the next
/// row at its own depth.
fn children(state: &State, setup: &str) -> Vec<String> {
    let rows = tree(state);
    let Some(at) = rows.iter().position(|(_, _, l)| *l == Leaf::Setup(setup.to_owned())) else {
        return Vec::new();
    };
    let depth = rows[at].1;
    rows[at + 1..].iter().take_while(|(_, d, _)| *d > depth).filter(|(_, d, _)| *d == depth + 1).map(|(n, _, _)| n.clone()).collect()
}

#[test]
fn a_setup_is_a_node_with_its_four_rows_and_its_operations() {
    let mut state = State::new();
    // No setups: one node for the implicit setup, with no radio.
    let labels = |s: &State| tree(s).into_iter().map(|(n, d, _)| (n, d)).collect::<Vec<_>>();
    let row = |n: &str, d: usize| (n.to_owned(), d);
    // Owner, 22 Dec (D2 fallback): Stock, Work zero, Tools, Fixtures, then the operations.
    let props = [row("Stock", 1), row("Work zero", 1), row("Tools", 1), row("Fixtures", 1)];
    let want: Vec<(String, usize)> = std::iter::once(row("Setup", 0)).chain(props).chain([row("(no operations yet)", 1), row("MODELS", 0), row("(no models yet)", 1)]).collect();
    assert_eq!(labels(&state), want);
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let node = |s: &State, n: &str| {
        let (rows, leaves) = panes::browser_rows(s);
        let ix = leaves.iter().position(|l| *l == Leaf::Setup(n.to_owned())).expect("setup node");
        (rows[ix].kind, rows[ix].selected)
    };
    assert_eq!(node(&state, "Setup1"), (tree_rows::Kind::Setup { radio: None, open: true }, true), "one setup: no choice, and its page is open");
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    for s in ["Setup1", "Setup2"] {
        assert_eq!(children(&state, s), ["Stock", "Work zero", "Tools", "Fixtures", "(no operations yet)"], "{s} has no other rows");
    }
    assert_eq!(node(&state, "Setup2"), (tree_rows::Kind::Setup { radio: Some(true), open: true }, true), "the last created is active");
    assert_eq!(node(&state, "Setup1"), (tree_rows::Kind::Setup { radio: Some(false), open: true }, false));
}

/// The Work zero row does not name an offset as if somebody had placed the zero.
#[test]
fn the_row_of_a_zero_that_nobody_placed_says_so() {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let says = |s: &State| panes::browser_rows(s).0.into_iter().find(|r| r.label == "Work zero").map(|r| r.suffix);
    assert_eq!(says(&state).as_deref(), Some("not placed"));
    run(&mut state, CommandKind::SetWcs { pos: [0.0; 3], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    assert_eq!(says(&state).as_deref(), Some("G54"));
}

/// The arrow of a setup folds its operations; the other setups stay.
#[test]
fn a_setup_folds_alone_and_with_the_whole_tree() {
    let mut state = State::new();
    for _ in 0..2 {
        run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    }
    state.set_setup_open("Setup1", false);
    assert!(children(&state, "Setup1").is_empty() && !children(&state, "Setup2").is_empty());
    state.set_browser_open(false);
    assert!(children(&state, "Setup2").is_empty(), "Collapse all folds each setup");
    state.set_browser_open(true);
    assert!(!children(&state, "Setup1").is_empty(), "Expand all opens each setup");
}

#[test]
fn operations_and_fixtures_sit_under_their_own_setup() {
    let mut shell = ShellUi::seeded();
    let state = &mut shell.state;
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    let source = model::find_by_name(&state.world, "Contour1").expect("seed op");
    let def = model::operation_of(&state.world, &source).expect("definition");
    run(state, CommandKind::CreateOperation { name: "Contour2".into(), tool: def.tool, src: def.src, params: def.params });
    let rows = tree(state);
    let op = |n: &str| rows.iter().position(|(_, _, l)| *l == Leaf::Op(n.to_owned())).expect("op row");
    let node = |s: &str| rows.iter().position(|(_, _, l)| *l == Leaf::Setup(s.to_owned())).expect("node");
    assert!(node("Setup1") < op("Contour1") && op("Contour1") < node("Setup2"), "Contour1 is Setup1's");
    assert!(op("Contour2") > node("Setup2"), "Contour2 joined the active Setup2");
    assert_eq!(rows[op("Contour1")].1, 1, "a direct child of its setup");
    // Setup1's facts count the seed's tool; a fixture stands under its setup's
    // Fixtures row, never among the Models (D39).
    let (r, _) = panes::browser_rows(state);
    assert!(r[node("Setup1")].suffix.lines().any(|l| l == "1 tool"), "{}", r[node("Setup1")].suffix);
    run(state, CommandKind::TagFixture { name: "Block".into(), setup: Some("Setup1".into()) });
    let (r, l) = panes::browser_rows(state);
    let at: Vec<usize> = (0..l.len()).filter(|i| l[*i] == Leaf::Model("Block".into())).collect();
    assert_eq!(at.len(), 1, "it stands in the tree one time");
    assert!(r[at[0]].suffix.starts_with("(fixture)"), "it says what it is: {}", r[at[0]].suffix);
    let fixtures = l.iter().position(|x| *x == Leaf::Prop("Setup1".into(), super::super::browser_setup_props::Prop::Fixtures)).expect("Fixtures row");
    let setup2 = l.iter().position(|x| *x == Leaf::Setup("Setup2".into())).expect("Setup2");
    let models = l.iter().position(|x| matches!(x, Leaf::Parent(_))).expect("MODELS");
    assert!(fixtures < at[0] && at[0] < setup2 && at[0] < models, "under Setup1's Fixtures row, not among the Models");
}

#[test]
fn the_radio_activates_a_setup_undoably() {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup2"));
    browser_pane::focus(&mut state, "Setup1");
    state.drain_actions();
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup1"));
    browser_pane::focus(&mut state, "Setup1");
    assert!(state.pending.is_empty(), "the active setup's radio queues nothing");
    run(&mut state, CommandKind::Undo);
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup2"), "undo restores");
}

#[test]
fn each_node_opens_its_page_and_activates_its_setup_first() {
    use super::super::browser_setup_props::Prop;
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    for (prop, want) in [
        (Prop::WorkZero, UiTarget::Wcs),
        (Prop::Stock, UiTarget::Stock),
        (Prop::Fixtures, UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures)),
        (Prop::Tools, UiTarget::SetupNode("Setup1".into(), SetupPage::Tools)),
    ] {
        run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
        browser_pane::click(&mut state, Leaf::Prop("Setup1".into(), prop));
        state.drain_actions();
        assert_eq!(state.pane_target(), want, "{prop:?}");
        assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup1"), "{prop:?} activates Setup1");
    }
    // The setup row opens its settings and activates nothing.
    browser_pane::click(&mut state, Leaf::Setup("Setup2".into()));
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup1"));
    browser_pane::open_stock(&mut state, "Setup2");
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::Stock);
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup2"), "a stock of another setup is never edited");
}

/// Each row that left the tree has its place: the setup's page and its menu.
#[test]
fn the_menu_of_a_setup_reaches_what_its_rows_did() {
    use crate::egui_app::setup_home::menu;
    let mut shell = ShellUi::seeded();
    let st = &mut shell.state;
    let ctx = camcraft_app::setup::active(&st.world);
    let ctx = ctx.as_deref();
    let find = |st: &State, label: &str| {
        fn walk(items: &[solidcraft_ui_kit::Item], label: &str) -> Option<solidcraft_ui_kit::Item> {
            items.iter().find_map(|i| if i.label == label { Some(i.clone()) } else { walk(&i.children, label) })
        }
        walk(&menu::items(st, ctx), label).unwrap_or_else(|| panic!("no {label:?} in the menu"))
    };
    let pick = |st: &mut State, label: &str| {
        let item = find(st, label);
        assert!(item.enabled, "{label} is live");
        menu::pick(&egui::Context::default(), st, ctx, &item.id);
    };
    pick(st, "Machine\u{2026}");
    assert!(st.machines_pane.window.is_some());
    pick(st, "Post process\u{2026}");
    assert!(st.post_window.is_some());
    pick(st, "Hide stock");
    assert!(st.active_stock_hidden());
    pick(st, "Show stock");
    assert!(!st.active_stock_hidden());
    pick(st, "Hide work zero");
    assert!(!st.hidden_offsets.is_empty());
    pick(st, "Show work zero");
    for label in ["Import fixture\u{2026}", "Insert from library\u{2026}", "Save fixture to library\u{2026}", "Add built-in vise\u{2026}", "Apply Cut Recipe\u{2026}", "Add go home after"] {
        assert!(find(st, label).enabled, "{label}");
    }
    assert!(!find(st, "Paste operation").enabled, "nothing copied");
    pick(st, "Add pause (M0) after");
    st.drain_actions();
    let (_, leaves) = panes::browser_rows(st);
    assert!(matches!(leaves.iter().rfind(|l| matches!(l, Leaf::Op(_) | Leaf::Entry(_))), Some(Leaf::Entry(_))), "at the end of the program");
    pick(st, "Delete work zero");
    st.drain_actions();
    assert!(camcraft_app::setup::wcs_entity(&st.world, ctx).is_none());
    st.run(CommandKind::Undo);
    assert!(camcraft_app::setup::wcs_entity(&st.world, ctx).is_some(), "one undo step");
}

#[test]
fn the_machine_and_post_pages_render_for_a_setup() {
    let mut harness = shell_harness();
    harness.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.run_steps(2);
    for (page, heading) in [
        (SetupPage::Machine, "Machine - Setup1"),
        (SetupPage::Post, "Post - Setup1"),
        (SetupPage::Fixtures, "Add workholding"),
        (SetupPage::Tools, "Time and travel"),
        (SetupPage::Settings, "Setup1"),
    ] {
        crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), page));
        harness.run_steps(2);
        // #6571: the Post node opens its window; Properties shows the pointer line at most.
        if page == SetupPage::Post {
            assert_eq!(harness.state().state.post_window.as_deref(), Some("Setup1"));
            assert!(harness.query_by_label(heading).is_none(), "Properties keeps its subject");
            continue;
        }
        if page == SetupPage::Machine {
            // #6570: the machine page is the Machines window's left column.
            assert_eq!(harness.state().state.machines_pane.window.as_deref(), Some("Setup1"));
            assert!(super::machines_window::has_left(&harness, "A machine for this setup only"), "{heading}");
            continue;
        }
        assert!(harness.query_by_label(heading).is_some(), "{heading}");
    }
    harness.state_mut().state.post_window = None;
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("A post for this setup only").is_none(), "settings page shows no mount radio");
}

#[test]
fn machine_and_post_verbs_land_on_the_active_setups_own_mount() {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    // Setup2 (active) takes its own post: the post verbs now edit only it.
    run(&mut state, CommandKind::SetupOwnPost { setup: "Setup2".into(), own: true });
    assert_eq!(camcraft_app::setup_mount::own_post(&state.world, Some("Setup2")), Some(PostRef::Builtin));
    run(&mut state, CommandKind::SelectPostNamed("Haas".into()));
    assert_eq!(camcraft_app::setup_mount::own_post(&state.world, Some("Setup2")), Some(PostRef::Named("Haas".into())));
    assert_eq!(posting::document_post_of(&state.world), PostRef::Builtin, "the document's post is untouched");
    assert_eq!(camcraft_app::setup_mount::post_of(&state.world, Some("Setup1")), PostRef::Builtin);
    // The machine verbs the same way.
    run(&mut state, CommandKind::SetupOwnMachine { setup: "Setup2".into(), own: true });
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    assert_eq!(camcraft_app::machine::kind_of(&state.world), camcraft_app::machine::Kind::Lathe);
    assert!(camcraft_app::machine::document_of(&state.world).1.is_none(), "the document mounts nothing still");
    run(&mut state, CommandKind::ActivateSetup(Some("Setup1".into())));
    assert_eq!(camcraft_app::machine::kind_of(&state.world), camcraft_app::machine::Kind::Mill, "Setup1 follows the document");
    // Undo walks every step back: Setup2 follows the document again.
    for _ in 0..5 {
        run(&mut state, CommandKind::Undo);
    }
    assert_eq!(camcraft_app::setup_mount::own_post(&state.world, Some("Setup2")), None);
    assert_eq!(camcraft_app::setup_mount::own_machine(&state.world, Some("Setup2")), None);
}

/// #745: the Machine page shows the overview as a label | value grid,
/// one row per fact, no `?` for an unstated minimum speed.
#[test]
fn the_machine_page_shows_a_property_grid() {
    let mut harness = shell_harness();
    harness.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    harness.run_steps(2);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    harness.run_steps(3);
    for label in ["Kind", "Machine", "Spindle", "Axes", "Tool changer", "Coolant", "Workspace", "Source"] {
        assert!(harness.query_all_by_label(label).next().is_some(), "row label {label}");
    }
    assert!(harness.query_by_label("Built-in: VMC 3-axis").is_some());
    assert!(harness.query_by_label_contains("?").is_none(), "no bare question mark");
}

/// The tooltip of a setup node has the facts that its rows showed: the stock,
/// the work zero, the tools. #7697: the Browser lists no tool of its own.
#[test]
fn the_tip_of_a_setup_has_its_facts() {
    let shell = ShellUi::seeded();
    let (rows, leaves) = panes::browser_rows(&shell.state);
    let ix = leaves.iter().position(|l| matches!(l, Leaf::Setup(_))).expect("the setup");
    let tip = super::super::browser_kit::row_tip(&rows[ix], &leaves[ix]);
    for fact in ["Stock: ", "Work zero: G54", "1 tool"] {
        assert!(tip.contains(fact), "{fact}: {tip}");
    }
    assert!(!rows[ix].subtitle.is_empty(), "the machine and the post stand under the name");
    assert!(!rows.iter().any(|r| r.label == "Project tools" || r.label == "Tools in this setup"));
}

/// Owner, 22 Dec (D2 fallback): a setup's row opens the matching group of
/// its page; a tool under Tools opens the tool.
#[test]
fn a_setup_row_opens_its_group_and_a_tool_row_its_tool() {
    use super::super::browser_setup_props::Prop;
    let mut shell = ShellUi::seeded();
    let state = &mut shell.state;
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    browser_pane::click(state, Leaf::Prop("Setup1".into(), Prop::Tools));
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::SetupNode("Setup1".into(), SetupPage::Tools));
    browser_pane::click(state, Leaf::Prop("Setup1".into(), Prop::Stock));
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::Stock);
    let (_, leaves) = panes::browser_rows(state);
    let tool = leaves.iter().find_map(|l| match l { Leaf::Tool(_, n) => Some(n.clone()), _ => None }).expect("the seed's tool under Tools");
    browser_pane::click(state, Leaf::Tool("Setup1".into(), tool.clone()));
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::Stock, "the setup stays the subject of Properties");
    assert_eq!(state.tool_library.as_ref().and_then(|v| v.open_tool()), Some(tool.as_str()), "in the tool library, as its row on the page");
}
