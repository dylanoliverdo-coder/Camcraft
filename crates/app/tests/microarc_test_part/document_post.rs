//! #4422: our microARC wrap fixture, posted through the document's post and
//! the setup's own post.
//! Provenance: our own commands, fixture, and built-in posts.

use super::{wrap_world, wrap_world_with};
use camcraft_app::posting::swing_pivot::PIVOT_NOT_STATED;
use camcraft_app::commands::{GenerateOperation, History, SelectPost, SetSetupPost};
use camcraft_app::schema::PostRef;
use camcraft_app::{posting, setup};
use flecs_ecs::prelude::World;
use std::path::Path;

fn executable_lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .expect("posted NC")
        .lines()
        .filter(|line| !line.starts_with('('))
        .map(str::to_owned)
        .collect()
}

fn regenerate(world: &World, history: &mut History) {
    for (name, _) in setup::operation_order(world) {
        history.execute(world, GenerateOperation::new(world, &name).expect("regenerate for the selected post"));
    }
}

#[test]
fn wrapped_document_post_matches_the_setup_post() {
    let world = wrap_world();
    let dir = tempfile::tempdir().expect("post output directory");
    let document_nc = dir.path().join("document.nc");
    let setup_nc = dir.path().join("setup.nc");
    let default_nc = dir.path().join("default.nc");
    let pathpilot = PostRef::Named("Tormach PathPilot".into());
    // #5455: a rotary document states its pivot on a setup, so the fixture
    // has one; it names no post of its own, so the document's post applies.
    assert_eq!(setup::names(&world), ["Setup1"], "the fixture's one setup");
    assert_eq!(setup::def_of(&world, "Setup1").and_then(|d| d.post), None, "the setup names no post");

    posting::post_mounts(&world, &document_nc).expect("explicit document PathPilot posts");
    let mut h = History::default();
    h.execute(&world, SelectPost::new(&world, PostRef::Builtin).expect("select default Fanuc"));
    regenerate(&world, &mut h);
    let verify = posting::verification_report(&world);
    assert!(verify.problems.is_empty(), "{:?}", verify.problems);
    let refusal = posting::post_mounts(&world, &default_nc).expect_err("Fanuc refuses the wrap");
    assert!(!default_nc.exists(), "a refusal writes no program");

    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(pathpilot)).expect("select setup PathPilot"));
    regenerate(&world, &mut h);
    posting::post_mounts(&world, &setup_nc).expect("explicit setup PathPilot posts");
    let document = executable_lines(&document_nc);
    assert_eq!(document, executable_lines(&setup_nc));
    assert!(document.iter().any(|line| line.starts_with("G93 G1")));
    assert!(document.iter().any(|line| line.split_whitespace().any(|word| word.starts_with('A'))));
    assert!(!document.iter().any(|line| line.split_whitespace().any(|word| word.starts_with('B'))));

    assert!(refusal.contains("tilted move commands B - the machine states no B rotary"), "{refusal}");
}

/// #5455: a setup-free document that turns the work on a level A line has
/// no setup to state its pivot on, so the gate refuses it by name before
/// any post runs, under the document's PathPilot and the default post.
#[test]
fn a_setup_free_wrap_document_is_refused_for_its_unstated_pivot() {
    let world = wrap_world_with(false);
    let dir = tempfile::tempdir().expect("post output directory");
    let out = dir.path().join("document.nc");
    assert!(setup::names(&world).is_empty(), "the document has no setup");
    let mut h = History::default();
    // The fixture's own document post first, then the default post.
    for post in [PostRef::Named("Tormach PathPilot".into()), PostRef::Builtin] {
        if posting::post_of(&world) != post {
            h.execute(&world, SelectPost::new(&world, post.clone()).expect("select the document post"));
            regenerate(&world, &mut h);
        }
        let refusal = posting::post_mounts(&world, &out).expect_err("an unstated pivot refuses the post");
        assert!(!out.exists(), "{post:?}: a refusal writes no program");
        assert!(refusal.contains(PIVOT_NOT_STATED) && refusal.contains("the document's setup"), "{post:?}: {refusal}");
    }
}
