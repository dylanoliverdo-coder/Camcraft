//! #6542: a machine that names its post selects that post for the setup,
//! marked `machine`; a post the user picked stays `user`; a machine that
//! names no post leaves the post; a machine that names a post that is not
//! installed is refused by name; older files load with their post kept.
//! Each arm is pinned on its own so that a change to one fails that arm.
//!
//! Provenance: our own tests over our own commands and shipped machine
//! files; no vendor material.
//!
//! New top-level binary on purpose: the arms need no existing suite's fixtures
//! and a hot file (`machine.rs`) must not grow (size law).
//!
//! Gate map (#6542): covers app::post_source, app::commands (LoadMachine,
//! SetSetupMachine, SelectPost, SetSetupPost), app::project (post_source).

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::commands::{CreateSetup, History, LoadMachine, SelectPost, SetSetupMachine, SetSetupPost};
use camcraft_app::post_source::{self, PostSource};
use camcraft_app::schema::PostRef;
use camcraft_app::{machine, posting, project, setup_mount};

const PATHPILOT: &str = "Tormach PathPilot";

fn one_setup() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    (world, h)
}

fn named(post: &str) -> PostRef {
    PostRef::Named(post.to_owned())
}

#[test]
fn a_machine_that_names_its_post_selects_it_for_the_setup_marked_machine() {
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), Some(named(PATHPILOT)));
    assert_eq!(posting::post_of(&world), named(PATHPILOT));
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::Machine);
    // One undo puts the machine and the post and its source back.
    h.undo(&world);
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), None);
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::Default);
    assert_eq!(posting::post_of(&world), PostRef::Builtin);
    // A machine mounted on a second machine replaces the machine's own earlier choice.
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "grblHAL 3-axis").expect("mount"));
    assert_eq!(posting::post_of(&world), named("grblHAL"), "a machine's post gives way to the next machine's");
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::Machine);
}

#[test]
fn a_post_the_user_picked_is_never_overwritten_by_a_mount() {
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(named("Haas"))).expect("pick"));
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::User);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    assert_eq!(posting::post_of(&world), named("Haas"), "the pick stays");
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::User);
    let offer = posting::post_offer(&world).expect("the mismatch is offered");
    assert_eq!(offer.post, named(PATHPILOT));
    // Picking the very post the machine chose is a pick: a later machine keeps it.
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(named(PATHPILOT))).expect("pick the same post"));
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::User);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "grblHAL 3-axis").expect("mount"));
    assert_eq!(posting::post_of(&world), named(PATHPILOT), "the user's pick stays over the next machine");
}

#[test]
fn a_document_post_the_user_picked_is_kept_for_a_setup_that_follows_it() {
    let (world, mut h) = one_setup();
    h.execute(&world, SelectPost::new(&world, named("Haas")).expect("pick"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), None, "the setup still follows the document");
    assert_eq!(posting::post_of(&world), named("Haas"));
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::User);
}

#[test]
fn a_machine_that_names_no_post_leaves_the_post_as_it_is() {
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "VMC 3-axis").expect("mount"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), None, "the setup keeps following the document");
    assert_eq!(posting::post_of(&world), PostRef::Builtin);
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::Default);
    // A post a machine chose stays when the next machine names none; it is no longer a machine's.
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "VMC 3-axis").expect("mount"));
    assert_eq!(posting::post_of(&world), named(PATHPILOT));
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::Default);
}

#[test]
fn a_machine_that_names_a_post_that_is_not_installed_is_refused_by_name() {
    let (world, _h) = one_setup();
    let text = posting::builtin_machine_text("VMC 3-axis").expect("shipped");
    let mut m = machine::parse_mch(text).expect("parses");
    m.post = Some("No Such Post".to_owned());
    let why = LoadMachine::new(&world, "x.mch".into(), Some(m.clone())).expect_err("refused").to_string();
    assert!(why.contains("No Such Post") && why.contains("not installed"), "{why}");
    let why = SetSetupMachine::new(&world, "Setup1", Some(("x.mch".into(), Some(m.clone())))).expect_err("refused").to_string();
    assert!(why.contains("No Such Post") && why.contains("not installed"), "{why}");
    m.post = Some("Fanuc Lathe".to_owned());
    let why = LoadMachine::new(&world, "x.mch".into(), Some(m)).expect_err("a lathe post on a mill").to_string();
    assert!(why.contains("Fanuc Lathe") && why.contains("does not serve a mill"), "{why}");
    assert_eq!(posting::post_of(&world), PostRef::Builtin, "nothing changed");
}

#[test]
fn the_source_is_stored_and_an_older_file_loads_with_its_post_kept() {
    let (world, mut h) = one_setup();
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX").expect("mount"));
    let text = project::save_text(&world).expect("save");
    let v: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(v["post_source"], json!("machine"), "{text}");
    let w = camcraft_app::world::new_world();
    project::open(&w, &text).expect("opens");
    assert_eq!((posting::post_of(&w), post_source::document(&w)), (named(PATHPILOT), PostSource::Machine));
    assert_eq!(project::save_text(&w).expect("save"), text, "round trip");

    // A file without the key and with a post of its own: a user pick, saved as it was.
    let (world, mut h) = one_setup();
    h.execute(&world, SelectPost::new(&world, named("Haas")).expect("pick"));
    let text = project::save_text(&world).expect("save");
    let mut v: Value = serde_json::from_str(&text).expect("json");
    assert!(v.get("post_source").is_none(), "a user pick of a post is what a file without the key reads as: {text}");
    v.as_object_mut().expect("object").remove("post_source");
    let w = camcraft_app::world::new_world();
    project::open(&w, &serde_json::to_string_pretty(&v).expect("text")).expect("an older file opens");
    assert_eq!((posting::post_of(&w), post_source::document(&w)), (named("Haas"), PostSource::User));
    // A file with the default post reads as default and a mount may select the machine's post.
    let (world, _h) = one_setup();
    let text = project::save_text(&world).expect("save");
    assert!(!text.contains("post_source"), "{text}");
    let w = camcraft_app::world::new_world();
    project::open(&w, &text).expect("opens");
    assert_eq!(post_source::document(&w), PostSource::Default);
    let mut h = History::default();
    h.execute(&w, LoadMachine::builtin(&w, "Tormach 770MX").expect("mount"));
    assert_eq!(posting::post_of(&w), named(PATHPILOT));
}

#[test]
fn a_file_that_states_an_unknown_source_loads_and_keeps_its_post() {
    // Document level: Haas with a future word reads as the inferred user pick; the default as default.
    for (post, want) in [(Some("Haas"), PostSource::User), (None, PostSource::Default)] {
        let (world, mut h) = one_setup();
        if let Some(p) = post {
            h.execute(&world, SelectPost::new(&world, named(p)).expect("pick"));
        }
        let mut v: Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
        v["post_source"] = json!("auto");
        let w = camcraft_app::world::new_world();
        project::open(&w, &serde_json::to_string(&v).expect("text")).expect("an unknown word never refuses the file");
        assert_eq!((post_source::document(&w), posting::post_of(&w)), (want, post.map_or(PostRef::Builtin, named)));
    }
    // Setup level.
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(named("Haas"))).expect("pick"));
    let mut v: Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
    set_setup_key(&mut v, json!("auto"));
    let w = camcraft_app::world::new_world();
    project::open(&w, &serde_json::to_string(&v).expect("text")).expect("opens");
    assert_eq!(setup_mount::own_post(&w, Some("Setup1")), Some(named("Haas")));
    assert_eq!(post_source::of_setup(&w, Some("Setup1")), PostSource::User);
}

/// Set `post_source` on the one setup row of a saved project.
fn set_setup_key(v: &mut Value, word: Value) {
    let rows = v["entities"].as_array_mut().expect("entities");
    let row = rows.iter_mut().find(|e| e["setup"].is_object()).expect("a setup row");
    row["setup"]["post_source"] = word;
}

#[test]
fn a_setups_own_post_is_read_from_the_file_and_kept_over_a_later_mount() {
    // An older file (no key) with a setup that owns Haas: a user pick, kept.
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(named("Haas"))).expect("pick"));
    let text = project::save_text(&world).expect("save");
    assert!(!text.contains("post_source"), "a user pick of a post writes no key: {text}");
    let w = camcraft_app::world::new_world();
    project::open(&w, &text).expect("opens");
    assert_eq!(post_source::of_setup(&w, Some("Setup1")), PostSource::User);
    let mut h = History::default();
    h.execute(&w, SetSetupMachine::builtin(&w, "Setup1", "Tormach 770MX").expect("mount"));
    assert_eq!(setup_mount::own_post(&w, Some("Setup1")), Some(named("Haas")), "the loaded pick is not replaced");
    // A machine-chosen setup post round-trips as `machine`, and a Fanuc pick as `user`.
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    let text = project::save_text(&world).expect("save");
    assert!(text.contains("\"post_source\": \"machine\""), "{text}");
    let w = camcraft_app::world::new_world();
    project::open(&w, &text).expect("opens");
    assert_eq!(post_source::of_setup(&w, Some("Setup1")), PostSource::Machine);
    assert_eq!(project::save_text(&w).expect("save"), text, "round trip");
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(PostRef::Builtin)).expect("pick Fanuc"));
    let text = project::save_text(&world).expect("save");
    assert!(text.contains("\"post_source\": \"user\""), "{text}");
    let w = camcraft_app::world::new_world();
    project::open(&w, &text).expect("opens");
    assert_eq!(post_source::of_setup(&w, Some("Setup1")), PostSource::User);
}

#[test]
fn undo_and_redo_restore_the_post_and_its_source_for_each_command() {
    let at = |w: &World| (posting::post_of(w), post_source::document(w));
    // Document: mount, pick, undo the pick (source back to machine), redo, undo all, redo all.
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX").expect("mount"));
    let mounted = at(&world);
    assert_eq!(mounted, (named(PATHPILOT), PostSource::Machine));
    h.execute(&world, SelectPost::new(&world, named("Haas")).expect("pick"));
    assert_eq!(at(&world), (named("Haas"), PostSource::User));
    h.undo(&world);
    assert_eq!(at(&world), mounted, "undo of the pick restores the source");
    h.redo(&world);
    assert_eq!(at(&world), (named("Haas"), PostSource::User), "redo of the pick");
    h.undo(&world);
    h.undo(&world);
    assert_eq!(at(&world), (PostRef::Builtin, PostSource::Default));
    h.redo(&world);
    assert_eq!(at(&world), mounted, "redo of the mount re-applies the post and its source");
    // Setup: the same for SetSetupMachine and SetSetupPost.
    let (world, mut h) = one_setup();
    let own = |w: &World| (setup_mount::own_post(w, Some("Setup1")), post_source::of_setup(w, Some("Setup1")));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("mount"));
    let mounted = own(&world);
    assert_eq!(mounted, (Some(named(PATHPILOT)), PostSource::Machine));
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(named("Haas"))).expect("pick"));
    h.undo(&world);
    assert_eq!(own(&world), mounted, "undo of the setup pick restores the source");
    h.redo(&world);
    assert_eq!(own(&world), (Some(named("Haas")), PostSource::User));
    h.undo(&world);
    h.undo(&world);
    assert_eq!(own(&world), (None, PostSource::Default));
    h.redo(&world);
    assert_eq!(own(&world), mounted, "redo of the setup mount");
}

#[test]
fn a_setup_that_goes_back_to_the_document_machine_takes_that_machines_post() {
    let (world, mut h) = one_setup();
    h.execute(&world, LoadMachine::builtin(&world, "grblHAL 3-axis").expect("document machine"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770MX").expect("own machine"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), Some(named(PATHPILOT)));
    // Follow the document's machine again: the machine's post follows, still marked machine.
    h.execute(&world, SetSetupMachine::new(&world, "Setup1", None).expect("follow the document"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), Some(named("grblHAL")));
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::Machine);
    h.undo(&world);
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), Some(named(PATHPILOT)), "undo");
    // A user pick survives the same step.
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(named("Haas"))).expect("pick"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup1", None).expect("follow the document"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), Some(named("Haas")));
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::User);
    // A setup that owns no post and follows a document machine that names none stays a follower.
    let (world, mut h) = one_setup();
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "VMC 3-axis").expect("own machine"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup1", None).expect("follow the document"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), None);
    assert_eq!(post_source::of_setup(&world, Some("Setup1")), PostSource::Default);
}
