//! Each document in the window has a setup (flow slice 5): a new one with
//! the default machine. A saved one without a setup opens and posts as saved.
//! Provenance: our own tests over our own document law; no vendor material.
//! Gate map: covers ui::state_first_setup.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, SetStock};
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::{posting, project, setup, setup_mount, tools};

use crate::state::{CommandKind, State};

const MACHINE: &str = "grblHAL 3-axis";

fn state_with_default(machine: Option<String>) -> State {
    let mut state = State::new();
    state.machines_pane.user_dir = Some(None);
    state.session_prefs.library.default_machine = machine;
    state
}

/// The start document has a setup, no undo step and no unsaved change.
fn assert_starts_with_setup(state: &State) {
    assert_eq!(setup::names(&state.world), ["Setup1"]);
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup1"));
    assert!(!state.history.can_undo(), "the first setup is no edit");
    assert!(!state.history.is_dirty(), "and no unsaved change");
}

#[test]
fn a_new_document_has_a_setup_on_the_default_machine() {
    let path = posting::builtin_path(MACHINE);
    let mut state = state_with_default(Some(path.clone()));
    state.run(CommandKind::NewDocument);
    assert_starts_with_setup(&state);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")).0, path);
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), PostRef::Named("grblHAL".into()));
    assert!(state.status.starts_with("new document - Setup1 on "), "{}", state.status);
}

#[test]
fn a_new_document_without_a_default_machine_names_the_missing_machine() {
    let mut state = state_with_default(None);
    state.run(CommandKind::NewDocument);
    assert_starts_with_setup(&state);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), (String::new(), None), "no machine is invented");
    assert_eq!(*state.status, "new document - Setup1, no machine yet");
}

/// A default that is not in the library gives a setup without a machine, and
/// says so: no other machine takes its place.
#[test]
fn a_refused_default_machine_is_said_and_not_replaced() {
    let mut state = state_with_default(Some("<builtin:gone>".into()));
    state.run(CommandKind::NewDocument);
    assert_starts_with_setup(&state);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")).1, None);
    assert!(state.status.contains("See Issues"), "{}", state.status);
}

/// The document that the window opens with keeps the line of the start.
#[test]
fn the_first_document_of_the_window_keeps_the_status_of_the_start() {
    let mut state = state_with_default(None);
    *state.status = "theme folder: none".into();
    state.start_with_setup_quietly();
    assert_starts_with_setup(&state);
    assert_eq!(*state.status, "theme folder: none");
    // A document that has a setup or an edit is not touched.
    let before = project::save_text(&state.world).expect("text");
    state.start_with_setup();
    assert_eq!(project::save_text(&state.world).expect("text"), before);
}

/// A faced block in a stock, generated, in a document without a setup. The
/// post writes the name of a setup in the program, when there is one.
fn faced_block() -> State {
    let mut state = State::new();
    let world = &state.world;
    let shape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    state.history.execute(world, SetStock::new(world, shape, Location::default()).expect("stock"));
    let tool = "EM-0400-2FL";
    let cutter = tools::catalog().into_iter().find(|(name, _)| *name == tool).expect("catalog tool").1;
    state.history.execute(world, AddTool::new(world, tool, cutter).expect("add tool"));
    let face = KindInfo::ALL.iter().position(|k| k.label == "Face").expect("the Face kind");
    let mut params = crate::operations::quick_params(face);
    if let OpParams::Face { clearance_z, cut_z, .. } = &mut params {
        *clearance_z = Height::fixed(25.0);
        *cut_z = Height::fixed(19.5);
    }
    state.history.execute(world, CreateOperation::new(world, "Face1", tool, SrcRef::Stock, params).expect("Face1"));
    state.history.execute(world, GenerateOperation::new(world, "Face1").expect("generate Face1"));
    state.doc_version += 1;
    state
}

/// A project saved without a setup opens as it was saved, also when the user
/// has a default machine: no setup, no machine, the same posted bytes, the
/// same file.
#[test]
fn a_saved_project_without_a_setup_opens_and_posts_as_it_was_saved() {
    let saved = faced_block();
    assert!(setup::names(&saved.world).is_empty(), "the fixture names no setup");
    let text = project::save_text(&saved.world).expect("project text");
    let program = |state: &State| posting::post_setup_unwritten(&state.world).expect("the program posts").program;
    let want = program(&saved);
    let dir = std::env::temp_dir().join(format!("camcraft-no-setup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join("old.camproj");
    std::fs::write(&path, &text).expect("the project");

    let mut state = state_with_default(Some(posting::builtin_path(MACHINE)));
    state.run(CommandKind::NewDocument);
    state.run(CommandKind::OpenProjectFile(path.clone()));
    assert!(setup::names(&state.world).is_empty(), "opening names no setup");
    assert_eq!(setup_mount::machine_of(&state.world, None), setup_mount::machine_of(&saved.world, None), "no default machine is mounted");
    assert!(!state.history.is_dirty());
    assert_eq!(program(&state), want, "the posted bytes");
    // The reason for the rule: the name of a setup is in the program.
    assert!(!want.contains("Setup1"));
    assert_eq!(project::save_text(&state.world).expect("project text"), text, "a save writes the same text");
    let _ = std::fs::remove_dir_all(dir);
}

/// One of two setups can be deleted. The one that is left has a stock and a
/// work zero of its own, so it stays while they would go with it.
#[test]
fn the_only_setup_is_not_deleted_with_its_stock() {
    let mut state = state_with_default(None);
    state.run(CommandKind::NewDocument);
    state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    state.run(CommandKind::DeleteSetup("Setup1".into()));
    assert_eq!(setup::names(&state.world), ["Setup2"]);
    state.run(CommandKind::DeleteSetup("Setup2".into()));
    assert_eq!(setup::names(&state.world), ["Setup2"]);
    let why = state.only_setup_refusal("Setup2").expect("its stock is its own");
    assert_eq!(why, "Setup2 is the only setup, and its stock and its work zero would go with it");
    assert!(state.status.contains(&why), "{}", *state.status);
}

/// The named setup of an older project only gives a name to what the document
/// has: it can go again, and the project is as it was. Undo brings it back.
#[test]
fn the_only_setup_of_an_older_project_can_go() {
    let mut state = State::new();
    let shape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    state.history.execute(&state.world, SetStock::new(&state.world, shape, Location::default()).expect("stock"));
    // The entities of the file: the name of the last active setup stays in it.
    let saved = |state: &State| project::save_text(&state.world).expect("text").split_once("\"entities\"").map(|(_, rest)| rest.to_owned());
    let before = saved(&state);
    state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    assert_eq!(state.only_setup_refusal("Setup1"), None);
    state.run(CommandKind::DeleteSetup("Setup1".into()));
    assert!(setup::names(&state.world).is_empty(), "{}", *state.status);
    assert_eq!(saved(&state), before, "the unnamed setup has the same stock");
    state.run(CommandKind::Undo);
    assert_eq!(setup::names(&state.world), ["Setup1"]);
}

/// "New setup" in a project that names none gives a second setup, not a name
/// for the first: one step, and undo takes both back.
#[test]
fn a_new_setup_beside_the_unnamed_one_is_one_step() {
    let mut state = state_with_default(None);
    state.add_setup(false);
    assert_eq!(setup::names(&state.world), ["Setup1", "Setup2"]);
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup2"));
    state.run(CommandKind::Undo);
    assert!(setup::names(&state.world).is_empty());
    state.run(CommandKind::NewDocument);
    state.add_setup(false);
    assert_eq!(setup::names(&state.world), ["Setup1", "Setup2"]);
}
