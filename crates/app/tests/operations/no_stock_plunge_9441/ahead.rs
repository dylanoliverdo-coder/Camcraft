//! #9441, the pins of the program ahead of the issue's job: a program that
//! cut the metal away lets B post with the "did not run" note, deleting it
//! makes B Stale, and suppressing it refuses the post by name.
//! Provenance: our own fixtures over plain shop practice (the issue's own job).
//! Gate map: covers app::operation (stamp_9441's ahead term).

use super::*;
use camcraft_app::commands::{CreateOperation, DeleteOperation, EditOperationParams, GenerateOperation};
use camcraft_app::operation::{OpStatus, status_of};

#[test]
fn an_operation_ahead_that_cut_the_metal_posts_with_a_note() {
    // m3-jay's section 2 and mkinney's section 2, PR #9475: operation A
    // (centre-cutting pocket) cut the metal above Top of Part away; B,
    // the issue's job, must post - the readings hold back on a program
    // ahead that cannot be staged, and the path says it did not judge.
    // B stands in the world as a real operation (m3-jay's zz_ahead
    // fixture): the prior plan reads the world's chain of the named
    // operation, so a generated path for an op that is not in the world
    // sees no program ahead and no doubt.
    let (world, mut h) = world_holed();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, None)).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, None)).expect("create B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    let op = camcraft_app::model::operation_of(&world, &b).expect("B op");
    let (path, w) = operation::generate(&world, &op, "B")
        .unwrap_or_else(|e| panic!("B must generate: {e}"));
    assert!(!path.moves.is_empty(), "B cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "A cut the metal away; B's feed must not be refused: {w:?}");
    assert!(
        path.notes.iter().any(|n| n.contains("did not run")),
        "the reading held back, so the path must say it did not judge: {:?}",
        path.notes
    );
    h.execute(&world, GenerateOperation::new(&world, "B").expect("generate B"));
    camcraft_app::posting::post_setup_unwritten(&world)
        .expect("the job with a program ahead that cut the metal must post (m3-jay, PR #9475)");
}

#[test]
fn an_operation_ahead_on_a_tilted_plane_posts_with_a_note() {
    // m3-jay's section 3: the same two operations on B90. `has_ahead()`
    // is false on every tilted plane (stage gives a tilted job no plan,
    // also with a program ahead), so the old guard never held anything
    // back and the note never showed; `doubted` holds the reading back
    // and the note shows. Generate only, no machine (the B90 rows of
    // the probes). B stands in the world as a real operation (m3-jay's
    // zz_tilted_ahead fixture) for the same reason as the upright pin:
    // the prior plan reads the world's chain of the named operation.
    let (world, mut h) = world_holed_tilted();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, Some(tilt90()))).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, Some(tilt90()))).expect("create B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    let op = camcraft_app::model::operation_of(&world, &b).expect("B op");
    let (path, w) = operation::generate(&world, &op, "B")
        .unwrap_or_else(|e| panic!("B must generate: {e}"));
    assert!(!path.moves.is_empty(), "B cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "A cut the metal away; B's feed must not be refused on the plane: {w:?}");
    assert!(
        path.notes.iter().any(|n| n.contains("did not run")),
        "the reading held back, so the path must say it did not judge: {:?}",
        path.notes
    );
}

#[test]
fn a_deleted_operation_ahead_makes_the_tilted_job_stale() {
    // uma-tbob, PR #9475: the held-back reading makes B's verdict depend
    // on the program ahead, so a posed tilted B digests the ahead chain
    // (stamp_9441): deleting A makes B Stale and the post refuses until
    // B generates again.
    let (world, mut h) = world_holed_tilted();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, Some(tilt90()))).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, Some(tilt90()))).expect("create B"));
    h.execute(&world, GenerateOperation::new(&world, "B").expect("generate B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    assert_eq!(status_of(&world, &b), OpStatus::Ok, "B generated against the world it stands in");
    h.execute(&world, DeleteOperation::new(&world, "A").expect("delete A"));
    assert_eq!(status_of(&world, &b), OpStatus::Stale, "deleting the program ahead must make B Stale (uma-tbob, PR #9475)");
    assert!(camcraft_app::posting::post_setup_unwritten(&world).is_err(), "a Stale B must refuse to post");
}

#[test]
fn a_suppressed_operation_ahead_refuses_the_tilted_job_by_name() {
    // PR #9475 blocker (rock-tbacon/mkinney): suppressing the program
    // ahead does NOT move the stamp (the digest reads the chain as
    // planned, `with_suppressed` keeps the toolpath and the stamp), so
    // B stays Ok - and the post gate is what refuses: it walks the
    // operations ahead of each operation whose #9441 verdict reads the
    // program ahead (`reads_ahead_of_own_setup`). The deleted row above
    // refused by Stale; this row refuses by name. The blocker's table:
    // "suppressed + Ok" posted the fault before the fix.
    let (world, mut h) = world_holed_tilted();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, Some(tilt90()))).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, Some(tilt90()))).expect("create B"));
    h.execute(&world, GenerateOperation::new(&world, "B").expect("generate B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    assert_eq!(status_of(&world, &b), OpStatus::Ok, "B generated against the world it stands in");
    h.execute(&world, EditOperationParams::with_suppressed(&world, "A", true).expect("suppress A"));
    assert_eq!(status_of(&world, &b), OpStatus::Ok, "suppressing A must not move the stamp - the gate is what refuses");
    let err = camcraft_app::posting::post_setup_unwritten(&world)
        .map(|_| ())
        .expect_err("a suppressed A ahead of a tilted B must refuse to post (PR #9475 blocker)");
    assert!(err.contains("operation B was generated against the cut of suppressed A"), "{err}");
    // Regenerating B does not launder the suppression: A is still
    // suppressed, and B was still generated against its cut.
    h.execute(&world, GenerateOperation::new(&world, "B").expect("regenerate B"));
    assert!(
        camcraft_app::posting::post_setup_unwritten(&world).is_err(),
        "the regenerated B must still refuse while A is suppressed"
    );
}
