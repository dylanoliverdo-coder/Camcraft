//! #6891: the one generation job service (`camcraft_app::jobs`) that the
//! GUI and MCP use. A job runs on its worker and lands as one undo step; a
//! cancelled run and a stale result land nothing and record nothing; a
//! refusal goes on its operation as a failure record.
//!
//! Gate map: covers app::jobs.
//! Provenance: our own tests over our own job service; no HSMWorks material.

use std::sync::mpsc;
use std::time::Duration;

use camcraft_app::commands::{GenRead, StagedGeneration};
use camcraft_app::jobs::{self, GenRun, Landed, Outcome, Started};

use super::*;

/// Start `OP` on a worker that waits for one message before it runs.
/// Returns the run, the message sender and the outcome receiver.
fn start_held(world: &World) -> (GenRun, mpsc::Sender<()>, mpsc::Receiver<Outcome>) {
    let staged = StagedGeneration::new(world, OP).expect("stages");
    let (go, hold) = mpsc::channel::<()>();
    let (tx, rx) = mpsc::channel();
    let before: jobs::BeforeRun = Box::new(move || {
        let _ = hold.recv();
    });
    let started = jobs::start(staged, Some(before), move |outcome| {
        let _ = tx.send(outcome);
    });
    let Started::Worker(run) = started else { panic!("the test host starts threads") };
    (run, go, rx)
}

fn refusal() -> camcraft_app::commands::CommandError {
    camcraft_app::commands::CommandError::Machining(format!("{OP}: refused for the test"))
}

fn outcome_of(go: &mpsc::Sender<()>, rx: &mpsc::Receiver<Outcome>) -> Outcome {
    go.send(()).expect("the worker waits");
    rx.recv_timeout(Duration::from_secs(60)).expect("the worker delivers an outcome")
}

#[test]
fn a_job_on_its_worker_lands_as_one_undo_step() {
    let (world, mut h) = world_with_face();
    let (run, go, rx) = start_held(&world);
    assert_eq!(run.name(), OP);
    let outcome = outcome_of(&go, &rx);
    let depth = h.done_len();
    assert!(matches!(jobs::land(&world, &mut h, &run, outcome, true), Landed::Written));
    assert_eq!(h.done_len(), depth + 1, "one undo step");
    assert!(path_of(&world).is_some(), "the path landed");
    assert!(h.undo(&world));
    assert!(path_of(&world).is_none(), "the undo takes it away");
}

/// A cancel sets the flag that the worker reads. Whatever the worker still
/// delivers lands nothing and records nothing, also a success.
#[test]
fn a_cancelled_run_lands_nothing_and_records_nothing() {
    let (world, mut h) = world_with_face();
    let (run, go, rx) = start_held(&world);
    assert!(!run.cancelled());
    run.cancel();
    assert!(run.cancelled() && run.cancel_flag().load(std::sync::atomic::Ordering::Relaxed), "the worker's flag is set");
    let outcome = outcome_of(&go, &rx);
    let depth = h.done_len();
    assert!(matches!(jobs::land(&world, &mut h, &run, outcome, true), Landed::Cancelled));
    // A success of a cancelled run (a job past its last cancel point) too.
    let late = StagedGeneration::new(&world, OP).and_then(StagedGeneration::finish);
    assert!(late.is_ok(), "a clear job generates");
    assert!(matches!(jobs::land(&world, &mut h, &run, late, true), Landed::Cancelled));
    assert_eq!(h.done_len(), depth, "no history entry");
    let e = model::find_by_name(&world, OP).expect("op");
    assert!(operation::failure_of(&world, &e).is_none(), "no failure record");
    assert!(path_of(&world).is_none(), "nothing landed");
}

/// The operation changes while its job runs: the result is discarded and
/// nothing is recorded; the new parameters stand.
#[test]
fn a_stale_result_is_discarded_and_not_recorded() {
    let (world, mut h) = world_with_face();
    let (run, go, rx) = start_held(&world);
    h.execute(&world, EditOperationParams::new(&world, OP, face(8.0)).expect("edit"));
    let outcome = outcome_of(&go, &rx);
    assert!(outcome.is_ok(), "the old inputs generate");
    let depth = h.done_len();
    assert!(matches!(jobs::land(&world, &mut h, &run, outcome, true), Landed::Discarded));
    assert_eq!(h.done_len(), depth, "no history entry");
    let e = model::find_by_name(&world, OP).expect("op");
    assert!(operation::failure_of(&world, &e).is_none(), "no failure record");
    assert_eq!(model::operation_of(&world, &e).expect("op").params, face(8.0), "the edit stands");
    assert!(path_of(&world).is_none(), "nothing landed");
}

/// A refusal of a job that ran on its worker goes on the operation as
/// one undo step, so the operation reads Failed.
#[test]
fn a_refusal_from_its_worker_is_recorded_on_its_operation() {
    let (world, mut h) = world_with_face();
    let (run, go, rx) = start_held(&world);
    drop(outcome_of(&go, &rx));
    let depth = h.done_len();
    let Landed::Refused { err, wrote, recorded } = jobs::land(&world, &mut h, &run, Err(refusal()), true) else {
        panic!("a refusal lands as one");
    };
    assert!(err.to_string().contains(OP), "{err}");
    assert!(wrote && recorded, "the failure is recorded");
    assert_eq!(h.done_len(), depth + 1, "one undo step");
    let e = model::find_by_name(&world, OP).expect("op");
    assert!(operation::failure_of(&world, &e).is_some(), "a failure record");
    assert_eq!(operation::status_of(&world, &e), operation::OpStatus::Failed);
    assert!(path_of(&world).is_none(), "nothing landed");
}

/// A refusal for inputs that changed while the job ran is not recorded:
/// the new inputs are untried. The surface still shows it (`recorded`).
#[test]
fn a_refusal_for_edited_inputs_is_shown_but_not_recorded() {
    let (world, mut h) = world_with_face();
    let (run, go, rx) = start_held(&world);
    h.execute(&world, EditOperationParams::new(&world, OP, face(8.0)).expect("edit"));
    drop(outcome_of(&go, &rx));
    let depth = h.done_len();
    let Landed::Refused { wrote, recorded, .. } = jobs::land(&world, &mut h, &run, Err(refusal()), true) else {
        panic!("a refusal lands as one");
    };
    assert!(!wrote && !recorded, "no record for the untried inputs");
    assert_eq!(h.done_len(), depth, "no history entry");
    let e = model::find_by_name(&world, OP).expect("op");
    assert!(operation::failure_of(&world, &e).is_none(), "the edit stands untried");
}

/// A refusal of a foreground run (it read the live inputs) is recorded.
#[test]
fn a_foreground_refusal_is_recorded() {
    let (world, mut h) = world_with_face();
    let run = GenRun::new(OP, GenRead::Now);
    let Landed::Refused { wrote, recorded, .. } = jobs::land(&world, &mut h, &run, Err(refusal()), false) else {
        panic!("a refusal lands as one");
    };
    assert!(wrote && recorded);
    let e = model::find_by_name(&world, OP).expect("op");
    assert_eq!(operation::status_of(&world, &e), operation::OpStatus::Failed);
}
