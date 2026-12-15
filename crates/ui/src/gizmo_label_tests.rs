//! #7015: the name beside the origin triad is the offset name of the
//! post that the owning setup posts with, not the WCS entity name.
//!
//! Provenance: our own test; no vendor material consulted.

use camcraft_app::commands::{SelectPost, SetSetupPost};
use camcraft_app::schema::PostRef;

use crate::interact::gizmos;
use crate::state::{CommandKind, State};

fn names(state: &State) -> Vec<String> {
    gizmos(state).into_iter().filter(|g| !g.world_axes).map(|g| g.name).collect()
}

fn moved_origin(state: &mut State) {
    state.pending.push_back(CommandKind::SetWcs { pos: [50.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    state.drain_actions();
}

fn with_setup(post: &str) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    state.drain_actions();
    moved_origin(&mut state);
    let cmd = SetSetupPost::new(&state.world, "Setup1", Some(PostRef::Named(post.into()))).expect("setup post");
    state.history.execute(&state.world, cmd);
    state
}

#[test]
fn an_iso_post_names_its_triad_g54() {
    assert_eq!(names(&with_setup("Fanuc")), ["G54"]);
}

#[test]
fn a_klartext_post_names_its_triad_preset_1() {
    assert_eq!(names(&with_setup("Heidenhain Klartext")), ["preset 1"]);
}

#[test]
fn a_post_change_renames_the_triad_and_keeps_its_origin() {
    let mut state = with_setup("Fanuc");
    let before = gizmos(&state).into_iter().find(|g| !g.world_axes).map(|g| g.pos);
    let cmd = SetSetupPost::new(&state.world, "Setup1", Some(PostRef::Named("Heidenhain Klartext".into()))).expect("post");
    state.history.execute(&state.world, cmd);
    assert_eq!(names(&state), ["preset 1"]);
    let after = gizmos(&state).into_iter().find(|g| !g.world_axes).map(|g| g.pos);
    assert_eq!(before, after, "the origin does not move");
}

#[test]
fn a_setup_free_document_follows_the_document_post() {
    let mut state = State::new();
    moved_origin(&mut state);
    assert_eq!(names(&state), ["G54"]);
    let cmd = SelectPost::new(&state.world, PostRef::Named("Heidenhain Klartext".into())).expect("post");
    state.history.execute(&state.world, cmd);
    assert_eq!(names(&state), ["preset 1"]);
}

#[test]
fn a_wcs_that_no_setup_owns_gets_the_neutral_word() {
    let state = with_setup("Fanuc");
    assert_eq!(crate::gizmo_label::of_wcs(&state.world, "Nobody/WCS"), crate::gizmo_label::NEUTRAL);
}

#[test]
fn a_setup_free_document_gives_a_foreign_wcs_the_neutral_word() {
    let state = State::new();
    assert_eq!(crate::gizmo_label::of_wcs(&state.world, "Nobody/WCS"), crate::gizmo_label::NEUTRAL);
}
