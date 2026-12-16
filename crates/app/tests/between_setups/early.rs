//! #7054: setups that disagree on the program-wide post options are
//! refused before the long checks (the streams, the stock simulation, the
//! engine run). A stale operation, which the stream build refuses first on
//! the old path, shows the order: the option refusal is named although no
//! operation could be judged. The words are those of the verification
//! clause. A setup change stays the post script's own refusal: each
//! dialect names it in its own words.
//! #7053: One file per setup on the active setup is the export selection,
//! not a disagreement; Pause against it, with another setup active, still is.
//! Provenance: our own fixtures over our own commands; no vendor material.

use camcraft_app::commands::{ActivateSetup, EditOperationParams, History, SetSetupPostOptions};
use camcraft_app::operation::OpParams;
use camcraft_app::posting;
use camcraft_app::schema::{BetweenSetups, PostOptions};
use flecs_ecs::prelude::World;

use super::{doc, face, post_as, tmp};

/// Move an input of `name` after its generation: the stream build
/// refuses it ("regenerate before posting").
fn stale(world: &World, h: &mut History, name: &str) {
    let mut p = face();
    if let OpParams::Face { stepover, .. } = &mut p {
        *stepover = 4.0;
    }
    h.execute(world, EditOperationParams::new(world, name, p).expect("edit"));
}

#[test]
fn setups_disagreeing_on_between_setups_are_named_before_any_operation_is_judged() {
    let (world, mut h) = doc();
    let split = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
    h.execute(&world, SetSetupPostOptions::new(&world, "Setup1", Some(split)).expect("Setup1 splits"));
    stale(&world, &mut h, "Face2");
    let dir = tmp("7054-mixed");
    let in_setup2 = "post blocked - setup 'Setup1' posts with other post options (between setups) than the active setup 'Setup2' \
- post the setups one at a time";
    // Setup2 (pause) active: the program post, and the one-file gate.
    assert_eq!(posting::post_mounts(&world, &dir.join("prog.nc")).expect_err("refused"), in_setup2);
    assert_eq!(post_as(&world, "Fanuc", "7054-gate").expect_err("refused"), in_setup2);
    // Setup1 (one file per setup) active: that choice is the export
    // selection for the batch (#7053), so it is no disagreement. Pause on
    // Setup2 is not a conflict here; the stale operation is named instead.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let why = posting::post_mounts(&world, &dir.join("prog.nc")).expect_err("refused");
    assert!(!why.contains("between setups"), "{why}");
    assert!(why.contains("Face2") && why.contains("regenerate"), "{why}");
    let written = std::fs::read_dir(&dir).map(Iterator::count).unwrap_or(usize::MAX);
    assert_eq!(written, 0, "a refused post writes no file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_setup_change_is_left_to_the_post_script() {
    // Setups that agree: nothing is refused early. The Carvera cannot stop
    // at the setup change, but its refusal is the engine's, after the
    // stream: here the stale operation is named first, as before.
    let (world, mut h) = doc();
    stale(&world, &mut h, "Face2");
    let why = post_as(&world, "Makera Carvera", "7054-carvera").expect_err("refused");
    assert!(why.contains("Face2") && why.contains("regenerate"), "{why}");
}
