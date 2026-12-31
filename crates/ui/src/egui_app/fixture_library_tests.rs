//! #339 slice 6 in the shell, structurally: the Fixtures node's menu
//! offers "Save fixture to library…" and "Insert from library…"; the
//! save dialog writes the checked fixture into the library file and
//! asks before replacing a name; the insert dialog lists the entries,
//! and its Insert queues one `InsertFixture` (undo takes it away);
//! Delete edits the file only after its confirmation. Driven through
//! the real dialog code in a kittest harness - no pixels (the snapshot
//! lane is release).
//! Provenance: our own tests over our own shell; no vendor material.

use egui::Vec2;
use crate::egui_app::test_harness::Harness;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::{ImportModel, TagFixture};
use camcraft_app::fixture;
use camcraft_app::fixture_library;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;

use crate::state::{CommandKind, FixtureLibDialog, State, TreeMenuTarget};

use super::fixture_library_dialog::{insert_command, window};
use super::fixture_menu::menu_rows;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| {
        p(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z })
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))])
        .collect()
}

/// A state with one fixture "Vise" and its own library folder.
fn state_with_vise(tag: &str) -> State {
    let mut state = State::new();
    let dir = std::env::temp_dir().join(format!("camcraft-ui-fixlib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    state.fixture_lib_dir = Some(dir);
    state.history.execute(&state.world, ImportModel::from_mesh("Vise", Mesh::from_facets(cube(p(0.0, 0.0, 0.0), p(80.0, 30.0, 20.0)))));
    state.history.execute(&state.world, TagFixture::new(&state.world, "Vise", None).expect("tag"));
    state.doc_version += 1;
    state
}

fn harness(state: State) -> Harness<'static, State> {
    Harness::builder().with_size(Vec2::new(900.0, 900.0)).build_ui_state(|ui, st: &mut State| window(ui.ctx(), st), state)
}

fn library_names(state: &State) -> Vec<String> {
    let path = state.fixture_library_path().expect("path");
    fixture_library::load(&path).expect("reads").into_iter().map(|e| e.name).collect()
}

#[test]
fn the_fixtures_node_menu_offers_save_and_insert_from_library() {
    let state = State::new();
    let rows = menu_rows(&state, &TreeMenuTarget::Fixtures("Setup2".into()));
    let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(
        labels,
        ["Fixtures", "Import fixture…", "Save fixture to library…", "Insert from library…", "Add built-in vise…", "Add accessory…", "Add fixture plate…"]
    );
    assert!(matches!(&rows[2].1, Some(CommandKind::FixtureLibrarySaveDialog(s)) if s == "Setup2"));
    assert!(matches!(&rows[3].1, Some(CommandKind::FixtureLibraryInsertDialog(s)) if s == "Setup2"));
}

#[test]
fn the_save_dialog_writes_the_fixture_and_asks_before_replacing() {
    let mut state = state_with_vise("save");
    state.pending.push_back(CommandKind::FixtureLibrarySaveDialog(String::new()));
    state.drain_actions();
    let Some(FixtureLibDialog::Save(d)) = &state.fixture_lib else { panic!("save dialog open") };
    assert_eq!(d.fixtures, [("Vise".to_owned(), true)], "a lone fixture starts checked");
    let mut h = harness(state);
    h.run();
    h.get_by_label("Save").click();
    h.run();
    assert!(h.state().fixture_lib.is_none(), "saved and closed: {:?}", h.state().fixture_lib);
    assert_eq!(library_names(h.state()), ["Vise"]);

    h.state_mut().open_fixture_library_save(String::new());
    h.run();
    h.get_by_label("Save").click();
    h.run();
    let Some(FixtureLibDialog::Save(d)) = &h.state().fixture_lib else { panic!("still open") };
    assert_eq!(d.confirm_replace.as_deref(), Some(&["Vise".to_owned()][..]), "a clash asks first");
    h.get_by_label("Replace Vise").click();
    h.run();
    assert!(h.state().fixture_lib.is_none(), "replaced and closed");
    assert_eq!(library_names(h.state()), ["Vise"]);
}

#[test]
fn the_insert_dialog_queues_one_undoable_insert_and_delete_asks_first() {
    let mut state = state_with_vise("insert");
    state.open_fixture_library_save(String::new());
    state.save_fixtures_to_library(false);
    state.open_fixture_library_insert(String::new());
    let Some(FixtureLibDialog::Insert(d)) = state.fixture_lib.as_mut() else { panic!("insert dialog open") };
    assert_eq!(d.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Vise"]);
    assert_eq!(d.selected.as_deref(), Some("Vise"), "the first entry is picked");
    d.pos = [100.0, 0.0, 0.0];
    let cmd = insert_command(d).expect("a command");
    assert!(matches!(&cmd, CommandKind::InsertFixtureFromLibrary { entry, setup: None, pos, .. } if entry == "Vise" && pos[0] == 100.0));

    let mut h = harness(state);
    h.run();
    h.get_by_label("Insert").click();
    h.run();
    h.state_mut().drain_actions();
    let w = &h.state().world;
    let copy = model::find_by_name(w, "Vise (2)").expect("inserted under the next free name");
    assert!(fixture::def_of(w, &copy).is_some(), "tagged as a fixture");
    assert_eq!(model::transform_of(w, &copy).map(|l| l.pos.x), Some(100.0));
    assert!(h.state().fixture_lib.is_none(), "insert closes the dialog");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(model::find_by_name(&st.world, "Vise (2)").is_none(), "one undo takes the insert");

    h.state_mut().open_fixture_library_insert(String::new());
    h.run();
    h.get_by_label("Delete from library…").click();
    h.run();
    assert_eq!(library_names(h.state()), ["Vise"], "nothing deleted before the confirmation");
    h.get_by_label("Delete Vise").click();
    h.run();
    assert!(library_names(h.state()).is_empty(), "confirmed delete edits the file");
    let Some(FixtureLibDialog::Insert(d)) = &h.state().fixture_lib else { panic!("still open") };
    assert!(d.rows.is_empty() && d.selected.is_none());
}

#[test]
fn a_corrupt_library_is_named_in_the_dialog_not_listed_as_empty() {
    let mut state = State::new();
    let dir = std::env::temp_dir().join(format!("camcraft-ui-fixlib-bad-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(dir.join(fixture_library::LIBRARY_FILE), "{\"format\":\"camcraft-fixtures\",\"version\":9}")
        .expect("write");
    state.fixture_lib_dir = Some(dir.clone());
    state.open_fixture_library_insert(String::new());
    let Some(FixtureLibDialog::Insert(d)) = &state.fixture_lib else { panic!("open") };
    assert!(d.error.as_deref().is_some_and(|e| e.contains("see Issues") && !e.contains("version 9")), "{:?}", d.error);
    let kept = state.issues_view.reasons.get("Fixture library").unwrap_or_default();
    assert!(kept.contains("version 9"), "the reason is a row of the card: {kept}");
    assert!(insert_command(d).is_none(), "nothing to insert");
    let _ = std::fs::remove_dir_all(&dir);
}

fn press(h: &mut Harness<'static, State>, key: egui::Key) {
    h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run();
}

fn replace_pending(tag: &str) -> Harness<'static, State> {
    let mut state = state_with_vise(tag);
    state.open_fixture_library_save(String::new());
    state.save_fixtures_to_library(false);
    state.open_fixture_library_save(String::new());
    state.save_fixtures_to_library(false);
    let mut h = harness(state);
    h.run();
    h
}

fn delete_pending(tag: &str) -> Harness<'static, State> {
    let mut state = state_with_vise(tag);
    state.open_fixture_library_save(String::new());
    state.save_fixtures_to_library(false);
    state.open_fixture_library_insert(String::new());
    let mut h = harness(state);
    h.run();
    h.get_by_label("Delete from library…").click();
    h.run();
    h
}

/// #5958: the Replace and Delete confirms are kit prompts. Enter answers
/// neither; Cancel and Escape drop only the question and keep the window
/// and the library file.
#[test]
fn enter_answers_neither_confirm_and_cancel_keeps_the_window() {
    let mut h = replace_pending("enter-replace");
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Save(d)) if d.confirm_replace.is_some()), "a clash asks first");
    press(&mut h, egui::Key::Enter);
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Save(d)) if d.confirm_replace.is_some()), "Enter replaced nothing");
    press(&mut h, egui::Key::Escape);
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Save(d)) if d.confirm_replace.is_none()), "Escape drops the question, keeps the window");
    assert_eq!(library_names(h.state()), ["Vise"]);

    let mut h = delete_pending("enter-delete");
    press(&mut h, egui::Key::Enter);
    assert_eq!(library_names(h.state()), ["Vise"], "Enter deleted nothing");
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Insert(d)) if d.confirm_delete.is_some()));
    // The window's own footer also has a Cancel: click the prompt's.
    let prompt = h.ctx.memory(|m| m.area_rect(egui::Id::unique("fixture-delete-prompt"))).expect("the prompt is laid out");
    h.get_all_by_label("Cancel").find(|n| prompt.contains_rect(n.rect())).expect("the prompt's Cancel").click();
    h.run();
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Insert(d)) if d.confirm_delete.is_none()), "Cancel: only the question goes");
    assert_eq!(library_names(h.state()), ["Vise"]);
}

/// The buttons of the harness, with a dialog button that the prompt covers
/// left out: where two buttons carry one name, the prompt's is the one
/// drawn last (#6302: the shorter save dialog leaves its own Cancel under
/// the prompt).
fn prompt_buttons<'a, S>(h: &'a Harness<'_, S>) -> Vec<egui_kittest::Node<'a>> {
    use egui_kittest::kittest::NodeT as _;
    let all: Vec<_> = h.get_all_by_role(Role::Button).collect();
    let name = |n: &egui_kittest::Node<'_>| n.accesskit_node().label();
    let last = |i: usize| !all[i + 1..].iter().any(|m| name(m) == name(&all[i]));
    let keep: Vec<bool> = (0..all.len()).map(last).collect();
    all.into_iter().zip(keep).filter_map(|(n, k)| k.then_some(n)).collect()
}

/// #6301: both confirms stand in the kit order (the named confirm, then
/// Cancel), Enter answers neither, and Escape drops only the question.
#[test]
fn the_fixture_confirms_keep_the_kit_order_and_keys() {
    use super::kit_prompt::pin::{assert_kit_order, prompt_rect};
    let mut h = replace_pending("order-replace");
    assert_kit_order(prompt_rect(&h.ctx, "fixture-replace-prompt"), prompt_buttons(&h), &["Replace Vise", "Cancel"]);
    assert!(h.query_by_label("Replace").is_none(), "no bare Replace");
    press(&mut h, egui::Key::Enter);
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Save(d)) if d.confirm_replace.is_some()), "Enter replaced nothing");
    press(&mut h, egui::Key::Escape);
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Save(d)) if d.confirm_replace.is_none()), "Escape: only the question goes");

    let mut h = delete_pending("order-delete");
    assert_kit_order(prompt_rect(&h.ctx, "fixture-delete-prompt"), prompt_buttons(&h), &["Delete Vise", "Cancel"]);
    press(&mut h, egui::Key::Enter);
    assert_eq!(library_names(h.state()), ["Vise"], "Enter deleted nothing");
    press(&mut h, egui::Key::Escape);
    assert!(matches!(&h.state().fixture_lib, Some(FixtureLibDialog::Insert(d)) if d.confirm_delete.is_none()), "Escape: only the question goes");
    assert_eq!(library_names(h.state()), ["Vise"]);
}

/// #6300 slice D: a fixture library action that works removes the row of an
/// earlier failure.
const AREA: &str = "Fixture library";

#[test]
fn a_good_fixture_save_clears_the_row() {
    let mut state = state_with_vise("clear6300-save");
    state.open_fixture_library_save(String::new());
    state.fail(AREA, "not saved", "old reason");
    state.save_fixtures_to_library(false);
    assert!(state.issues_view.reasons.get(AREA).is_none(), "a good save clears the row");
}

fn saved_vise(tag: &str) -> (State, String) {
    let mut state = state_with_vise(tag);
    state.open_fixture_library_save(String::new());
    state.save_fixtures_to_library(false);
    let name = library_names(&state).remove(0);
    (state, name)
}

#[test]
fn a_good_fixture_insert_clears_the_row() {
    let (mut state, name) = saved_vise("clear6300-insert");
    state.open_fixture_library_insert(String::new());
    state.fail(AREA, "fixture not inserted", "old reason");
    state.pending.push_back(CommandKind::InsertFixtureFromLibrary { entry: name, setup: None, pos: [0.0; 3], rpy_deg: [0.0; 3] });
    state.drain_actions();
    assert!(state.fixture_lib.is_none(), "the insert worked");
    assert!(state.issues_view.reasons.get(AREA).is_none(), "a good insert clears the row");
}

#[test]
fn a_good_fixture_delete_clears_the_row() {
    let (mut state, name) = saved_vise("clear6300-delete");
    state.open_fixture_library_insert(String::new());
    state.fail(AREA, "not deleted", "old reason");
    state.delete_library_entry(&name);
    assert!(state.issues_view.reasons.get(AREA).is_none(), "a good delete clears the row");
}

/// #6302: each "Placed by" option writes its own datum into the draft.
#[test]
fn each_placed_by_option_writes_its_own_datum() {
    use camcraft_app::fixture_library::DatumChoice;
    let mut state = state_with_vise("datum");
    state.pending.push_back(CommandKind::FixtureLibrarySaveDialog(String::new()));
    state.drain_actions();
    let mut h = harness(state);
    h.run();
    let datum = |h: &Harness<'static, State>| match &h.state().fixture_lib {
        Some(FixtureLibDialog::Save(d)) => d.datum,
        other => panic!("save dialog open, got {other:?}"),
    };
    assert_eq!(datum(&h), DatumChoice::ModelOrigin, "the save dialog starts on the model origin");
    h.pick_choice("Placed by", "Bottom centre");
    assert_eq!(datum(&h), DatumChoice::BottomCentre, "Bottom centre");
    h.pick_choice("Placed by", "Model origin");
    assert_eq!(datum(&h), DatumChoice::ModelOrigin, "Model origin");
}
