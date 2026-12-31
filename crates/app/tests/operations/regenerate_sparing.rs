//! #6721: `RegenerateAll::sparing` regenerates the Stale operations except
//! the ones it is told to spare (those Stale before a linked model's
//! update). A spared op is never staged, keeps its old path and its Stale
//! tag, and is not named as skipped; skip-on-fail, rounds and the one undo
//! unit are `RegenerateAll::new`'s.
//! Provenance: our own tests over our own commands.

use super::*;

// #6962: the stale-reason pins for Run and Alt picks ride this module.
#[path = "../pocket_support/mod.rs"]
mod pocket_support;
#[path = "chain_pick_stale.rs"]
mod chain_pick_stale;

/// The 10 x 10 x 5 part with two generated operations, Face1 (4 mm) and
/// Contour1 (6 mm), both Stale after one model update.
pub(super) fn two_stale() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    add_tool(&world, &mut history, "EM-0400-2FL");
    add_tool(&world, &mut history, "EM-0600-4FL");
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    for (name, tool, params) in
        [("Face1", "EM-0400-2FL", face_params_5()), ("Contour1", "EM-0600-4FL", contour_params())]
    {
        let cmd = CreateOperation::new(&world, name, tool, SrcRef::Entity("part".into()), params);
        history.execute(&world, cmd.expect("create"));
        history.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    history.execute(&world, UpdateModel::new(&world, "part", prism_10x10x5()).expect("update"));
    assert_eq!((status(&world, "Face1"), status(&world, "Contour1")), (OpStatus::Stale, OpStatus::Stale));
    (world, history)
}

#[test]
fn a_spared_op_is_left_stale_and_unnamed_and_the_rest_regenerates_in_one_undo_unit() {
    let (world, mut history) = two_stale();
    let face_path = cache(&world, "Face1").expect("face cache").path;
    let cmd = RegenerateAll::sparing(&world, vec!["Face1".to_owned()]);
    assert_eq!(cmd.regenerated(), 1, "Contour1 only");
    assert!(cmd.skipped().is_empty(), "a spared op is not a skip: {:?}", cmd.skipped());
    history.execute(&world, cmd);
    assert_eq!(status(&world, "Contour1"), OpStatus::Ok);
    assert_eq!(status(&world, "Face1"), OpStatus::Stale, "spared: still Stale");
    assert_eq!(cache(&world, "Face1").expect("face cache").path, face_path, "spared: its old path");
    assert!(history.undo(&world), "one undo unit");
    assert_eq!(status(&world, "Contour1"), OpStatus::Stale);
}

#[test]
fn sparing_nothing_is_regenerate_all() {
    let (world, _history) = two_stale();
    let all = RegenerateAll::new(&world);
    let none_spared = RegenerateAll::sparing(&world, Vec::new());
    assert_eq!((none_spared.regenerated(), none_spared.skipped().len()), (all.regenerated(), all.skipped().len()));
    assert_eq!(none_spared.regenerated(), 2);
}

#[test]
fn a_failing_op_that_is_not_spared_is_still_skipped_by_name() {
    let (world, mut history) = two_stale();
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete tool"));
    let cmd = RegenerateAll::sparing(&world, Vec::new());
    assert_eq!(cmd.regenerated(), 1);
    assert_eq!(cmd.skipped().iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Face1"]);
    // Spared, the same op is neither run nor named.
    let cmd = RegenerateAll::sparing(&world, vec!["Face1".to_owned()]);
    assert_eq!((cmd.regenerated(), cmd.skipped().len()), (1, 0));
}

#[test]
fn the_worker_batch_spares_the_same_ops() {
    let (world, _history) = two_stale();
    let mut batch = RegenerateBatch::new(&world).sparing(vec!["Contour1".to_owned()]);
    let mut names = Vec::new();
    while let Some(round) = batch.next_round(&world) {
        names.extend(round.names().map(str::to_owned));
        batch.land(round.finish());
    }
    assert_eq!(names, ["Face1"], "the spared op is never staged");
    let cmd = batch.finish(&world);
    assert!(cmd.skipped().is_empty(), "nor named at the cap: {:?}", cmd.skipped());
}
