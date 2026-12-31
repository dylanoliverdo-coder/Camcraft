//! A waiting action and the page know their thing by itself, not by its name: keys that
//! come in one frame, another project with the same names, a name that comes back on
//! another thing, and a body that an agent deletes.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, DeleteEntity, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::{model, setup};

use super::super::*;
use super::rows::{H, active, click, marked, st, there, window};
use crate::egui_app::panes::{Cmd, run_cmd};
use crate::setup_groups::HomeGroup;
use crate::state::SetupPage;

/// Undo and Delete, or Redo and Delete, in one frame: Delete takes what was marked at the
/// press. The undo takes the activation of Setup2 back, and the thing of Setup1 stays.
#[test]
fn a_delete_beside_an_undo_takes_the_thing_of_the_press() {
    for label in ["Work zero", "Stock"] {
        let mut h = window();
        click(&mut h, &format!("Browser: {label}"), 1);
        let w = &h.state().state.world;
        let of = |s: &str| if label == "Stock" { setup::stock_entity_name(w, Some(s)) } else { setup::wcs_entity_name(w, Some(s)) };
        let (one, two) = (of("Setup1"), of("Setup2"));
        assert_eq!((active(&h).as_deref(), h.state().state.selected_names()), (Some("Setup2"), vec![two.clone()]), "the input state");
        run_cmd(Cmd::Undo, st(&mut h));
        run_cmd(Cmd::Delete, st(&mut h));
        h.run_steps(4);
        assert_eq!(active(&h).as_deref(), Some("Setup1"), "the undo ran");
        assert!(there(&h, &one) && !there(&h, &two), "{label}: {}", *h.state().state.status);
    }
}

/// The undo takes the picked thing away: there is nothing to delete, and nothing else goes.
#[test]
fn a_delete_of_a_thing_that_an_undo_took_is_dropped() {
    let mut h = window();
    crate::actions::copy_operation(st(&mut h), "Contour1");
    crate::actions::paste_operation(st(&mut h));
    h.run_steps(4);
    assert_eq!(h.state().state.selected_names(), ["Contour1 Copy"], "the input state");
    let before = model::named_entities(&h.state().state.world).len();
    run_cmd(Cmd::Undo, st(&mut h));
    run_cmd(Cmd::Delete, st(&mut h));
    h.run_steps(4);
    assert!(there(&h, "Contour1") && !there(&h, "Contour1 Copy"));
    assert_eq!(model::named_entities(&h.state().state.world).len(), before - 1, "{}", *h.state().state.status);
    assert!(h.state().state.status.contains("Contour1 Copy is not there any more"), "{}", *h.state().state.status);
}

/// Delete that waits while another project opens stays with the old one, also after a
/// click on a door in the same frame.
#[test]
fn a_delete_does_not_go_to_a_project_that_opens() {
    let text = camcraft_app::project::save_text(&ShellUi::seeded().state.world).expect("saved");
    let path = std::env::temp_dir().join(format!("camcraft-other-project-{}.camproj", std::process::id()));
    std::fs::write(&path, text).expect("a file");
    for door in [false, true] {
        let mut h = window();
        assert_eq!(h.state().state.selected_names(), ["Contour1"], "the input state");
        let s = st(&mut h);
        s.history.mark_clean();
        s.pending.push_back(CommandKind::OpenProjectFile(path.clone()));
        run_cmd(Cmd::Delete, s);
        if door {
            run_cmd(Cmd::Stock, s);
        }
        h.run_steps(6);
        let s = &h.state().state;
        assert!(setup::names(&s.world) != ["Setup1", "Setup2"], "the other project is open: {}", *s.status);
        assert!(there(&h, "Contour1"), "door {door}: {}", *s.status);
        assert!(!s.history.can_undo(), "door {door}: nothing was done to the new project");
    }
    let _ = std::fs::remove_file(&path);
}

pub(super) fn agent(h: &mut H, act: impl FnOnce(&mut State)) {
    let s = st(h);
    act(s);
    s.doc_version += 1;
    s.note_external_model_group_change();
    h.run_steps(4);
}

/// A name that comes back on another thing opens nothing and picks nothing: a tool, and
/// another operation. The operation itself comes back with the undo of its delete.
#[test]
fn a_name_on_another_thing_is_not_the_thing() {
    for kind in ["tool", "operation", "undo"] {
        let mut h = window();
        let w = &h.state().state.world;
        let op = model::operation_of(w, &model::find_by_name(w, "Contour1").expect("there")).expect("an operation");
        let tool = model::tool_of(w, &model::find_by_name(w, &op.tool).expect("its tool")).expect("a tool");
        h.key_press(egui::Key::Delete);
        h.run_steps(4);
        assert!(!there(&h, "Contour1"), "the input state");
        agent(&mut h, |s| match kind {
            "tool" => s.history.execute(&s.world, AddTool::new(&s.world, "Contour1", tool).expect("a tool")),
            "operation" => s.history.execute(&s.world, CreateOperation::new(&s.world, "Contour1", &op.tool, op.src.clone(), op.params.clone()).expect("an operation")),
            _ => assert!(s.history.undo(&s.world)),
        });
        assert!(there(&h, "Contour1"), "{kind}");
        let picked = h.state().state.selected_names();
        if kind == "undo" {
            assert_eq!((picked.as_slice(), h.state().state.open_operation()), (&["Contour1".to_owned()][..], Some("Contour1")));
            continue;
        }
        assert!(picked.is_empty(), "{kind}: {picked:?}");
        assert_eq!(h.state().state.open_operation(), None, "{kind}");
        h.key_press(egui::Key::Delete);
        h.run_steps(4);
        assert!(there(&h, "Contour1"), "{kind}: {}", *h.state().state.status);
    }
}

/// The page of a stock that is gone does not pick a body with the name of the stock.
#[test]
fn the_page_of_a_stock_picks_no_body() {
    let mut h = window();
    click(&mut h, "Browser: Stock", 0);
    let name = h.state().state.selected_names().first().cloned().expect("the stock");
    h.key_press(egui::Key::Delete);
    h.run_steps(4);
    assert!(!there(&h, &name) && h.state().state.pane_target() == UiTarget::Stock, "the input state");
    let mesh = cube(Point3::ZERO, Point3::new(20.0, 20.0, 20.0));
    agent(&mut h, |s| s.history.execute(&s.world, ImportModel::from_mesh(&name, mesh)));
    assert!(there(&h, &name) && h.state().state.selected_names().is_empty(), "{:?}", h.state().state.selected_names());
}

/// An agent deletes a body that is picked in the view beside the open operation: the page
/// stays, with the number that is typed in it.
#[test]
fn a_body_that_goes_does_not_close_the_page() {
    let mut h = window();
    let s = st(&mut h);
    s.history.execute(&s.world, ImportModel::from_mesh("Side", cube(Point3::new(200.0, 0.0, 0.0), Point3::new(220.0, 20.0, 20.0))));
    s.doc_version += 1;
    h.run_steps(3);
    st(&mut h).pending.push_back(CommandKind::Select(Some("Side".into())));
    h.run_steps(3);
    assert_eq!((h.state().state.open_operation(), h.state().state.selected_names()), (Some("Contour1"), vec!["Side".to_owned()]), "the input state");
    let s = st(&mut h);
    let camcraft_app::operation::OpParams::Contour { feed, .. } = &mut s.op_ui.params else { panic!("a contour") };
    *feed = 777.0;
    agent(&mut h, |s| s.history.execute(&s.world, DeleteEntity::new(&s.world, "Side").expect("gone")));
    let s = &h.state().state;
    assert_eq!((s.open_operation(), s.selected_names()), (Some("Contour1"), Vec::new()));
    assert!(matches!(&s.op_ui.params, camcraft_app::operation::OpParams::Contour { feed, .. } if *feed == 777.0), "the typed number stays");
}

/// The undo of a click in the view belongs to the page that it was made for: after a door
/// to another page it does not pick the old operation under that page.
#[test]
fn an_undo_of_a_view_click_stays_with_its_page() {
    let mut h = window();
    let s = st(&mut h);
    s.geo_pick = crate::state::GeoPick::Model;
    s.remember_selection_for_undo(None);
    s.pending.push_back(CommandKind::Select(None));
    h.run_steps(3);
    assert!(h.state().state.selected_names().is_empty(), "the input state");
    click(&mut h, "Browser: Fixtures", 0);
    run_cmd(Cmd::Undo, st(&mut h));
    h.run_steps(3);
    let s = &h.state().state;
    assert!(!(s.open_operation().is_none() && s.selected_names() == ["Contour1"]), "{:?}: {}", marked(&h), *s.status);
}

/// A folded setup names the thing inside that Delete takes.
#[test]
fn a_folded_setup_names_what_delete_takes() {
    let mut h = window();
    for (row, words) in [("Browser: Work zero", "Work zero is marked"), ("Browser: Stock", "Stock is marked"), ("Browser: Contour1", "Contour1 is marked")] {
        st(&mut h).set_setup_open("Setup1", true);
        h.run_steps(2);
        let at = if row.ends_with("Contour1") { super::rows::row(&h, "Contour1") } else { row.to_owned() };
        click(&mut h, &at, 0);
        st(&mut h).set_setup_open("Setup1", false);
        let (rows, leaves) = panes::browser_rows(&h.state().state);
        let at = leaves.iter().position(|l| matches!(l, crate::egui_app::browser_tree::Leaf::Setup(n) if n == "Setup1")).expect("its row");
        assert!(rows[at].selected, "{row}");
        assert!(rows[at].subtitle.contains(words), "{row}: {}", rows[at].subtitle);
    }
    // Nothing inside is picked: the machine and the post, as before.
    click(&mut h, "Browser: Setup1", 0);
    let (rows, _) = panes::browser_rows(&h.state().state);
    assert!(rows.iter().all(|r| !r.subtitle.contains("is marked")));
}

/// The folder of a pattern has no page of its own: the page is the one of its setup.
#[test]
fn a_pattern_folder_opens_the_page_of_its_setup() {
    let mut h = window();
    let s = st(&mut h);
    s.copy_operation("Contour1");
    s.paste_operation_into(Some("Setup2"));
    s.settle();
    let kind = camcraft_app::schema::PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
    let folder = camcraft_app::commands::CreatePatternFolder::new(&s.world, &kind, Default::default(), &["Contour1 Copy".to_owned()]).expect("a folder");
    s.history.execute(&s.world, folder);
    s.doc_version += 1;
    let name = model::named_entities(&s.world).into_iter().find(|(_, e)| camcraft_app::pattern_folder::is_pattern(&s.world, e)).map(|(n, _)| n).expect("the folder");
    crate::egui_app::browser_pane::click(s, crate::egui_app::browser_tree::Leaf::Op(name.clone()));
    h.run_steps(4);
    assert_eq!(active(&h).as_deref(), Some("Setup1"), "a look");
    assert_eq!(h.state().state.pane_target(), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    assert_eq!((h.state().state.selected_names(), marked(&h).len()), (vec![name], 1));
}

/// A third group folds the oldest one, never the one with the button of an armed pick.
#[test]
fn an_armed_pick_keeps_its_group_open() {
    let mut h = window();
    h.set_size(Vec2::new(1366.0, 2600.0));
    h.run_steps(3);
    click(&mut h, "Browser: Work zero", 0);
    st(&mut h).wcs_ui.pick_anchor = true;
    h.run_steps(3);
    assert!(h.state().state.wcs_ui.pick_anchor, "the input state");
    for group in [HomeGroup::Stock, HomeGroup::Tools] {
        st(&mut h).setup_groups.set_open(group, true);
        h.run_steps(4);
    }
    let s = &h.state().state;
    assert!(s.wcs_ui.pick_anchor && s.setup_groups.is_open(HomeGroup::WorkZero) && s.setup_groups.is_open(HomeGroup::Tools), "{}", *s.status);
}

/// The index swing that Issues refuses takes the tick of Machine away, with its reason.
#[test]
fn a_swing_that_is_refused_has_no_tick() {
    use crate::egui_app::op_page::groups::Check;
    let mut h = window();
    st(&mut h).run(CommandKind::LoadBuiltinMachine("Tormach 770MX + microARC 4".into()));
    st(&mut h).run(CommandKind::SetupNoseToAxis { setup: "Setup1".into(), value: Some(5000.0) });
    crate::actions::target(st(&mut h), UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.run_steps(4);
    assert_eq!(crate::egui_app::setup_home::checklist::machine(&h.state().state, Some("Setup1")).0, Check::Issue);
    st(&mut h).setup_groups.set_open(crate::setup_groups::HomeGroup::Machine, true);
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("The index swing check refuses the stated figure").next().is_some());
}

/// The speed limit of the chuck that is typed and not entered is in the file of a Save.
#[test]
fn a_save_takes_the_typed_speed_limit() {
    let file = std::env::temp_dir().join(format!("camcraft-typed-limit-{}.camproj", std::process::id()));
    let mut h = window();
    let s = st(&mut h);
    s.run(CommandKind::LoadBuiltinMachine("TURNING CENTER 2-AXIS".into()));
    s.run(CommandKind::SetSetupWorkholdingRpm { setup: "Setup1".into(), max_rpm: Some(3000.0) });
    s.project_path = Some(file.clone());
    crate::actions::target(s, UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures));
    h.run_steps(4);
    let limit = |s: &State| camcraft_app::setup_workholding::of(&s.world, Some("Setup1"));
    assert_eq!(limit(&h.state().state), Some(3000.0), "the input state: {}", *h.state().state.status);
    let label = crate::egui_app::setup_workholding_row::ROW_LABEL;
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).scroll_to_me();
    h.run_steps(3);
    let at = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).rect().center();
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("1000".into()));
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    h.run_steps(8);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    let mut saved = State::new();
    saved.adopt_loaded_document(camcraft_app::project::load_document_text(&text).expect("saved"));
    assert_eq!(limit(&saved), Some(1000.0), "{}", *h.state().state.status);
}

/// "Make Setup1 active" beside the refusal does what the radio does, and the operation
/// stays open with its picks.
#[test]
fn the_button_beside_the_refusal_activates_the_setup() {
    let mut h = window();
    crate::egui_app::browser_pane::focus(st(&mut h), "Setup2");
    let s = st(&mut h);
    s.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    s.op_groups.show_only(s.op_ui.params.kind(), s.op_tab);
    h.run_steps(4);
    let steps = h.state().state.history.done_len();
    click(&mut h, "Make Setup1 active", 0);
    assert_eq!((active(&h).as_deref(), h.state().state.history.done_len()), (Some("Setup1"), steps + 1));
    assert_eq!((h.state().state.open_operation(), h.state().state.selected_names()), (Some("Contour1"), vec!["Contour1".to_owned()]));
    assert!(h.query_by_label("Make Setup1 active").is_none() && crate::pick_home::other_setup(&h.state().state).is_none());
}

/// What waits in the queue is for the thing of the click: not for another one that has its
/// name by then, and still for it when it has a new name.
#[test]
fn a_waiting_action_never_moves_to_another_thing() {
    let mut h = window();
    let s = st(&mut h);
    let op = model::operation_of(&s.world, &model::find_by_name(&s.world, "Contour1").expect("there")).expect("an operation");
    let tool = model::tool_of(&s.world, &model::find_by_name(&s.world, &op.tool).expect("its tool")).expect("a tool");
    let delete = s.held(CommandKind::DeleteByName("Contour1".into()));
    let pick = s.held(CommandKind::SetOperationGeometry { name: "Contour1".into(), items: Vec::new() });
    s.history.execute(&s.world, DeleteEntity::new(&s.world, "Contour1").expect("gone"));
    s.history.execute(&s.world, CreateOperation::new(&s.world, "Contour1", &op.tool, op.src.clone(), op.params.clone()).expect("another one"));
    s.doc_version += 1;
    let steps = s.history.done_len();
    for act in [delete, pick] {
        s.run(act);
        assert!(s.status.contains("Contour1 is not there any more"), "{}", *s.status);
        assert_eq!(s.history.done_len(), steps);
    }
    s.run(CommandKind::AddTool { name: "Spare".into(), tool });
    let delete = s.held(CommandKind::DeleteTool("Spare".into()));
    s.run(CommandKind::RenameTool { from: "Spare".into(), to: "Renamed".into() });
    s.run(delete);
    assert!(["Spare", "Renamed"].iter().all(|n| model::find_by_name(&s.world, n).is_none()), "{}", *s.status);
}

/// The Tools row of a setup lists the tools of the table on its page: not one that only an
/// operation of another setup uses.
#[test]
fn the_tools_row_lists_the_tools_of_its_page() {
    use crate::egui_app::browser_tree::Leaf;
    let h = window();
    let (_, leaves) = panes::browser_rows(&h.state().state);
    let of = |setup: &str| leaves.iter().filter(|l| matches!(l, Leaf::Tool(s, _) if s == setup)).count();
    assert_eq!((of("Setup1"), of("Setup2")), (1, 0));
}

/// The same project in two tabs: its things have the same names, and can have the same
/// entities. What waited for the first tab is dropped in the second one.
#[test]
fn a_waiting_action_stays_with_its_project() {
    let text = camcraft_app::project::save_text(&ShellUi::seeded().state.world).expect("saved");
    let mut s = ShellUi::fresh().state;
    let open = |s: &mut State| s.adopt_loaded_document(camcraft_app::project::load_document_text(&text).expect("it opens"));
    open(&mut s);
    let delete = s.held(CommandKind::DeleteByName("Contour1".into()));
    open(&mut s);
    s.run(delete);
    assert!(s.status.contains("Another project is open now"), "{}", *s.status);
    assert!(model::find_by_name(&s.world, "Contour1").is_some() && !s.history.can_undo());
}
