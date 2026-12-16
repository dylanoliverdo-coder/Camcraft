//! #2257: a generation split for a background worker. Staging then
//! finishing gives the same command as `GenerateOperation::new`, and a
//! finished result knows when its operation changed since it was staged
//! (an edit, an undo of a generation, a delete), so the UI never writes
//! old parameters over newer ones.
//!
//! Gate map: covers app::commands::operation (generate), app::jobs.
//! Provenance: our own tests over our own commands; no HSMWorks material.

mod area_support;
mod common;
// #6891: the job service that lands a staged generation.
#[path = "generate_staged/jobs.rs"]
mod job_service;

use area_support::*;
use camcraft_app::commands::{CreateSetup, DeleteOperation, GenerateOperation, StagedGeneration};

const OP: &str = "Face1";

fn world_with_face() -> (World, History) {
    let world = block_world();
    let mut h = History::default();
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Stock, face(9.0)).expect("create"));
    (world, h)
}

fn path_of(world: &World) -> Option<camcraft_app::schema::Toolpath> {
    model::find_by_name(world, OP).and_then(|e| model::toolpath_of(world, &e))
}

#[test]
fn staged_then_finished_lands_what_the_one_shot_command_lands() {
    let (world, mut h) = world_with_face();
    let staged = StagedGeneration::new(&world, OP).expect("stages");
    assert_eq!(staged.name(), OP);
    let done = staged.finish().expect("finishes");
    assert_eq!(done.name(), OP);
    assert!(done.still_current(&world));
    h.execute(&world, done);
    let a = path_of(&world).expect("a path");
    assert!(h.undo(&world));
    h.execute(&world, GenerateOperation::new(&world, OP).expect("one shot"));
    assert_eq!(path_of(&world).expect("a path"), a, "the same path either way");
}

#[test]
fn a_result_is_stale_after_an_edit_a_generation_or_a_delete() {
    let (world, mut h) = world_with_face();
    let done = StagedGeneration::new(&world, OP).and_then(StagedGeneration::finish).expect("generates");
    // An edit of the parameters.
    let p = face(8.0);
    h.execute(&world, EditOperationParams::new(&world, OP, p).expect("edit"));
    assert!(!done.still_current(&world), "an edit makes it stale");
    assert!(h.undo(&world));
    assert!(done.still_current(&world), "undoing the edit restores the staged state");
    // Another generation landed meanwhile: the cache moved.
    h.execute(&world, GenerateOperation::new(&world, OP).expect("generate"));
    assert!(!done.still_current(&world), "a newer cache makes it stale");
    assert!(h.undo(&world));
    // The operation is gone.
    h.execute(&world, DeleteOperation::new(&world, OP).expect("delete"));
    assert!(!done.still_current(&world), "a deleted operation takes nothing");
}

/// #4444 S1: a worker thread that holds a staged job until the test
/// releases it, so that the test controls the order of the edits and the
/// late result without a sleep.
struct HeldWorker {
    release: std::sync::mpsc::Sender<()>,
    done: std::thread::JoinHandle<Option<GenerateOperation>>,
}

fn hold(staged: StagedGeneration) -> HeldWorker {
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let done = std::thread::spawn(move || {
        wait.recv().ok()?;
        staged.finish().ok()
    });
    HeldWorker { release, done }
}

impl HeldWorker {
    /// Let the worker finish and give its result (None: it refused).
    fn deliver(self) -> Option<GenerateOperation> {
        self.release.send(()).expect("the held worker waits");
        self.done.join().expect("the worker thread")
    }
}

#[test]
fn a_result_held_on_its_worker_is_stale_after_two_edits_land_first() {
    // A is staged and held; edits B and C land; A finishes late on its
    // worker thread. A must not land over C.
    let (world, mut h) = world_with_face();
    let held = hold(StagedGeneration::new(&world, OP).expect("stages"));
    h.execute(&world, EditOperationParams::new(&world, OP, face(8.0)).expect("edit B"));
    h.execute(&world, EditOperationParams::new(&world, OP, face(7.0)).expect("edit C"));
    let late = held.deliver().expect("A finishes");
    assert!(!late.still_current(&world), "a late result of A is stale after B and C");
    assert!(path_of(&world).is_none(), "nothing landed");
    // The same hold with no edit between: the result is current and lands.
    let held = hold(StagedGeneration::new(&world, OP).expect("stages C"));
    let done = held.deliver().expect("C finishes");
    assert!(done.still_current(&world), "no edit: the held result is current");
    h.execute(&world, done);
    assert!(path_of(&world).is_some(), "the current result lands");
}

/// #3035: staging a 3D Pocket after a cut reads the world only. The
/// stock simulation of the program ahead runs in `finish`, on the
/// worker's thread, so an MCP session or the GUI stays free while it
/// runs. The finished path is the path the one-shot command lands.
#[test]
fn a_rest_reading_pocket_simulates_the_program_ahead_in_its_job_not_at_staging() {
    let (world, mut h) = world_with_face();
    h.execute(&world, GenerateOperation::new(&world, OP).expect("the face cuts"));
    let p3d = operation::retype_params(&pocket(10.0, 5.0), OpType::Pocket3D as usize);
    let src = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Rough3D", TOOL, src, p3d).expect("create"));

    let before = camcraft_app::rest::prior_simulations();
    let staged = StagedGeneration::new(&world, "Rough3D").expect("stages");
    assert_eq!(camcraft_app::rest::prior_simulations(), before, "staging simulates nothing");
    let (done, simulated) = std::thread::spawn(move || {
        let n = camcraft_app::rest::prior_simulations();
        let done = staged.finish();
        (done, camcraft_app::rest::prior_simulations() - n)
    })
    .join()
    .expect("the worker thread");
    assert_eq!(simulated, 1, "the job simulates the face ahead once");
    let done = done.expect("finishes");
    assert!(done.still_current(&world));
    h.execute(&world, done);
    let staged_path = model::find_by_name(&world, "Rough3D").and_then(|e| model::toolpath_of(&world, &e)).expect("a path");
    assert!(h.undo(&world));
    h.execute(&world, GenerateOperation::new(&world, "Rough3D").expect("one shot"));
    let one_shot = model::find_by_name(&world, "Rough3D").and_then(|e| model::toolpath_of(&world, &e)).expect("a path");
    assert_eq!(staged_path, one_shot, "the same path either way");
}

/// #3035: a generation finished with a set cancel flag stops at its
/// first cancel point and refuses by name with no path. A clear flag
/// generates as `finish` does.
#[test]
fn a_cancelled_staged_generation_refuses_with_no_path() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    let (world, _h) = world_with_face();
    let staged = StagedGeneration::new(&world, OP).expect("stages");
    let Err(e) = staged.finish_cancellable(Arc::new(AtomicBool::new(true))) else {
        panic!("a cancelled generation must refuse");
    };
    let text = e.to_string();
    assert!(text.contains(OP) && text.contains("cancelled"), "{text}");
    let staged = StagedGeneration::new(&world, OP).expect("stages");
    assert!(staged.finish_cancellable(Arc::new(AtomicBool::new(false))).is_ok(), "a clear flag generates");
}

#[test]
fn a_cancelled_rest_reading_pocket_stops_before_prior_simulation() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    let (world, mut h) = world_with_face();
    h.execute(&world, GenerateOperation::new(&world, OP).expect("the face cuts"));
    let p3d = operation::retype_params(&pocket(10.0, 5.0), OpType::Pocket3D as usize);
    let src = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Rough3D", TOOL, src, p3d).expect("create"));

    let staged = StagedGeneration::new(&world, "Rough3D").expect("stages");
    let Err(e) = staged.finish_cancellable(Arc::new(AtomicBool::new(true))) else {
        panic!("a cancelled rest generation must refuse");
    };
    let text = e.to_string();
    assert!(text.contains("Rough3D") && text.contains("cancelled"), "{text}");
}

/// #4444 S2: a Pocket3D that reads the program ahead, with its face cut.
fn world_with_rest_pocket() -> (World, History) {
    let (world, mut h) = world_with_face();
    h.execute(&world, GenerateOperation::new(&world, OP).expect("the face cuts"));
    let p3d = operation::retype_params(&pocket(10.0, 5.0), OpType::Pocket3D as usize);
    let src = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Rough3D", TOOL, src, p3d).expect("create"));
    (world, h)
}

/// #4444 S2: an edit of an input that is not the operation's own record
/// (here the predecessor that its rest material reads) makes a late
/// success stale. Its operation record, cache and failure are unchanged,
/// so only the inputs stamp sees it.
#[test]
fn late_success_after_a_predecessor_edit_is_discarded() {
    let (world, mut h) = world_with_rest_pocket();
    let done = StagedGeneration::new(&world, "Rough3D").and_then(StagedGeneration::finish).expect("generates");
    assert!(done.still_current(&world), "no edit: current");
    h.execute(&world, EditOperationParams::new(&world, OP, face(8.0)).expect("edit the face"));
    h.execute(&world, GenerateOperation::new(&world, OP).expect("the face cuts again"));
    assert!(!done.still_current(&world), "the material ahead changed: the late result is stale");
    // An undo of both puts the inputs back as they were at staging.
    assert!(h.undo(&world) && h.undo(&world));
    assert!(done.still_current(&world), "the staged inputs are back: current again");
}

/// #4444 S2: a stock edit leaves the operation record as it was; the
/// inputs stamp makes the late success stale.
#[test]
fn late_success_after_a_stock_edit_is_discarded() {
    let (world, mut h) = world_with_face();
    let done = StagedGeneration::new(&world, OP).and_then(StagedGeneration::finish).expect("generates");
    let stock = SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 60.0, dz: 20.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    assert!(!done.still_current(&world), "the stock changed: the late result is stale");
    assert!(h.undo(&world));
    assert!(done.still_current(&world), "the stock is back: current again");
}

/// #4444 S2: a deleted and re-created operation of the same name, with
/// the same values, is a new target. The old run's success and its
/// refusal do not land on it.
#[test]
fn recreated_operation_rejects_the_old_result() {
    use camcraft_app::commands::{record_refusal, CommandError, RecordGenerationFailure};
    let (world, mut h) = world_with_face();
    let staged = StagedGeneration::new(&world, OP).expect("stages");
    let read = staged.read();
    let done = staged.finish().expect("generates");
    let refusal = CommandError::Machining(format!("{OP}: refused for the test"));
    let record = RecordGenerationFailure::new(&world, OP, &refusal).expect("a record for the old operation");
    assert!(record.still_current(&world), "the old operation: current");
    h.execute(&world, DeleteOperation::new(&world, OP).expect("delete"));
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Stock, face(9.0)).expect("re-create"));
    assert!(!done.still_current(&world), "the re-created operation takes no old success");
    assert!(!record.still_current(&world), "the re-created operation takes no old failure record");
    let depth = h.done_len();
    assert!(!record_refusal(&world, &mut h, OP, &refusal, read), "the re-created operation takes no old failure");
    assert_eq!(h.done_len(), depth, "no history entry");
    let e = model::find_by_name(&world, OP).expect("the new operation");
    assert!(operation::failure_of(&world, &e).is_none(), "no failure record");
    // The same run against its own operation lands both ways.
    let staged = StagedGeneration::new(&world, OP).expect("stages");
    let read = staged.read();
    assert!(staged.finish().expect("generates").still_current(&world), "its own target: current");
    assert!(record_refusal(&world, &mut h, OP, &refusal, read), "its own target: the failure is recorded");
    // The Undo of a Delete spawns a new entity with the same operation,
    // cache and failure: only the entity tells them apart. It is a new
    // target, so a run that was out during the Delete and its Undo lands
    // nothing (discarded, named, by the caller).
    assert!(h.undo(&world), "the failure record goes");
    let staged = StagedGeneration::new(&world, OP).expect("stages");
    let read = staged.read();
    let done = staged.finish().expect("generates");
    h.execute(&world, DeleteOperation::new(&world, OP).expect("delete"));
    assert!(h.undo(&world), "the delete is undone");
    let e = model::find_by_name(&world, OP).expect("the op is back");
    assert!(model::toolpath_of(&world, &e).is_none() && operation::failure_of(&world, &e).is_none(), "the same values as at staging");
    assert!(!done.still_current(&world), "an undone delete is a new target: no old success");
    let depth = h.done_len();
    assert!(!record_refusal(&world, &mut h, OP, &refusal, read), "an undone delete is a new target: no old failure");
    assert_eq!(h.done_len(), depth, "no history entry");
}

/// #4444 S2: A is staged, edits B and C land, then A's refusal arrives.
/// C stays as it is, untried: no failure record, no history entry.
#[test]
fn late_failure_after_two_edits_does_not_replace_current_state() {
    use camcraft_app::commands::{record_refusal, CommandError};
    let (world, mut h) = world_with_face();
    let read = StagedGeneration::new(&world, OP).expect("stages A").read();
    h.execute(&world, EditOperationParams::new(&world, OP, face(8.0)).expect("edit B"));
    h.execute(&world, EditOperationParams::new(&world, OP, face(7.0)).expect("edit C"));
    let depth = h.done_len();
    let refusal = CommandError::Machining(format!("{OP}: refused for the test"));
    assert!(!record_refusal(&world, &mut h, OP, &refusal, read), "A's failure is not about C");
    assert_eq!(h.done_len(), depth, "no history entry");
    let e = model::find_by_name(&world, OP).expect("op");
    assert!(operation::failure_of(&world, &e).is_none(), "C is untried");
    assert_eq!(model::operation_of(&world, &e).expect("op").params, face(7.0), "C stands");
    assert!(path_of(&world).is_none(), "nothing landed");
}

/// #4444 S2: a held batch round after a stock edit is not current (its
/// operation record is unchanged), and current again after the undo.
#[test]
fn a_batch_round_after_a_stock_edit_is_not_current() {
    use camcraft_app::commands::RegenerateBatch;
    let (world, mut h) = world_with_face();
    // A generated face, then edited: it reads Stale.
    h.execute(&world, GenerateOperation::new(&world, OP).expect("generate"));
    h.execute(&world, EditOperationParams::new(&world, OP, face(8.0)).expect("edit"));
    let mut batch = RegenerateBatch::new(&world);
    let round = batch.next_round(&world).expect("the face is stale").finish();
    assert!(batch.still_current(&world, &round), "no edit: current");
    let stock = SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 60.0, dz: 20.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    assert!(!batch.still_current(&world, &round), "the stock changed: the round is stale");
    assert!(h.undo(&world));
    assert!(batch.still_current(&world, &round), "the stock is back: current again");
    // A Delete and its Undo put the same values back on a new entity.
    h.execute(&world, DeleteOperation::new(&world, OP).expect("delete"));
    assert!(h.undo(&world), "the delete is undone");
    assert!(!batch.still_current(&world, &round), "an undone delete is a new target: the round is stale");
}

/// #4444 S2: Face1 in Setup1, and Face2 in Setup2 on the stock that
/// Setup1 leaves; both are Stale, so they stage in one round. The stepped
/// batch checks each round against the world it was staged in (not with
/// Face1 already applied when it checks Face2), so every round stays
/// current, and the batch lands the paths of the one-shot `RegenerateAll`.
#[test]
fn carried_setup_batch_matches_program_order() {
    use camcraft_app::commands::{RegenerateAll, RegenerateBatch, SetSetupStockSource};
    use camcraft_app::setup_stock::StockSource;
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(17.0)).expect("Face1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, face(16.0)).expect("Face2"));
    // Setup2 starts from what Setup1 leaves: Face2's stamp reads Face1.
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    // Generated in program order, then both edited: both read Stale.
    for (name, cut) in [("Face1", 17.5), ("Face2", 15.5)] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        h.execute(&world, EditOperationParams::new(&world, name, face(cut)).expect("edit"));
    }
    let paths = |world: &World| -> Vec<Option<camcraft_app::schema::Toolpath>> {
        ["Face1", "Face2"].iter().map(|n| model::find_by_name(world, n).and_then(|e| model::toolpath_of(world, &e))).collect()
    };
    let mut batch = RegenerateBatch::new(&world);
    while let Some(round) = batch.next_round(&world) {
        let round = round.finish();
        assert!(batch.still_current(&world, &round), "a round of an unedited program is current");
        batch.land(round);
    }
    h.execute(&world, batch.finish(&world));
    let stepped = paths(&world);
    assert!(stepped.iter().all(Option::is_some), "both faces generated");
    let records = |world: &World| -> Vec<Option<Operation>> {
        ["Face1", "Face2"].iter().map(|n| model::find_by_name(world, n).and_then(|e| model::operation_of(world, &e))).collect()
    };
    let stepped_ops = records(&world);
    for n in ["Face1", "Face2"] {
        let e = model::find_by_name(&world, n).expect("op");
        assert_eq!(operation::status_of(&world, &e), operation::OpStatus::Ok, "{n} reads Ok after the batch");
    }
    assert!(h.undo(&world));
    h.execute(&world, RegenerateAll::new(&world));
    assert_eq!(paths(&world), stepped, "the stepped batch lands the one-shot paths");
    assert_eq!(records(&world), stepped_ops, "and the same records (stamps)");
    // The serial program order: Face1, then Face2 on what Face1 leaves.
    assert!(h.undo(&world));
    for n in ["Face1", "Face2"] {
        h.execute(&world, GenerateOperation::new(&world, n).expect("generate"));
    }
    assert_eq!(paths(&world), stepped, "the serial program order lands the same paths");
    assert_eq!(records(&world), stepped_ops, "and the same records (stamps)");
}
