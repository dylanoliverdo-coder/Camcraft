//! #6955: a Regenerate round with a cancel flag and a progress sink for
//! each operation. The flag and the sinks are installed inside each
//! parallel task, so the generators on the pool threads see them. A round
//! whose flag is set runs no job to its end and lands no path; a round
//! that is not cancelled counts into the sink of each operation.
//! Provenance: our own tests over our own commands.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use camcraft_app::commands::GenerationProgress;

use super::*;

fn sinks(n: usize) -> Vec<Arc<GenerationProgress>> {
    (0..n).map(|_| Arc::new(GenerationProgress::new())).collect()
}

/// A cancelled batch writes no path and no history entry: every job of the
/// round refuses, no sink reads complete, and the batch command is empty.
#[test]
fn a_round_with_its_flag_set_stops_every_job_and_lands_nothing() {
    let (world, history) = regenerate_sparing::two_stale();
    let done = history.done_len();
    let mut batch = RegenerateBatch::new(&world);
    let round = batch.next_round(&world).expect("two Stale operations");
    let sinks = sinks(round.names().count());
    assert!(!sinks.is_empty(), "the first round has an operation");
    let cancel = Arc::new(AtomicBool::new(true));
    batch.land(round.finish_watched(Arc::clone(&cancel), sinks.clone()));
    for (ix, sink) in sinks.iter().enumerate() {
        let reading = sink.reading();
        assert!(!reading.complete, "operation {ix} was stopped, not completed: {reading:?}");
        assert_ne!(reading.percent, Some(100), "operation {ix} shows no success");
    }
    let command = batch.finish(&world);
    assert_eq!(command.regenerated(), 0, "no path of a cancelled round is kept");
    assert_eq!(history.done_len(), done, "no history entry");
    assert_eq!((status(&world, "Face1"), status(&world, "Contour1")), (OpStatus::Stale, OpStatus::Stale));
}

/// Without the flag each operation counts into its own sink and completes
/// there, and the batch is the same as the one without sinks.
#[test]
fn a_round_that_is_not_cancelled_completes_each_sink_and_lands_both() {
    let (world, _history) = regenerate_sparing::two_stale();
    let mut batch = RegenerateBatch::new(&world);
    let round = batch.next_round(&world).expect("two Stale operations");
    let sinks = sinks(round.names().count());
    batch.land(round.finish_watched(Arc::new(AtomicBool::new(false)), sinks.clone()));
    assert!(sinks.iter().all(|s| s.reading().complete), "each sink saw its own job finish");
    assert_eq!(batch.finish(&world).regenerated(), sinks.len(), "each job of the round landed");
}

/// Only the cancel flag decides: the flag is the batch's one flag, so a
/// flag that is set later does not change a finished round.
#[test]
fn the_flag_is_read_not_consumed() {
    let flag = Arc::new(AtomicBool::new(false));
    let (world, _history) = regenerate_sparing::two_stale();
    let mut batch = RegenerateBatch::new(&world);
    let round = batch.next_round(&world).expect("round");
    let sinks = sinks(round.names().count());
    let n = sinks.len();
    batch.land(round.finish_watched(Arc::clone(&flag), sinks));
    flag.store(true, Ordering::Relaxed);
    assert_eq!(batch.finish(&world).regenerated(), n, "a late cancel changes no finished result");
}

/// A cancel in round 2, after round 1 landed in the batch: the batch is
/// dropped (as the UI's Cancel does) and nothing reached the world or the
/// history. Round 2 has its flag set, so its job refuses.
#[test]
fn a_cancel_in_round_two_leaves_the_world_and_the_history_as_they_were() {
    let (world, history) = regenerate_sparing::two_stale();
    let done = history.done_len();
    let paths = |w: &World| (cache(w, "Face1").map(|c| c.path), cache(w, "Contour1").map(|c| c.path));
    let before = paths(&world);
    let mut batch = RegenerateBatch::new(&world);
    let one = batch.next_round(&world).expect("round 1");
    let n1 = one.names().count();
    batch.land(one.finish_watched(Arc::new(AtomicBool::new(false)), sinks(n1)));
    let two = batch.next_round(&world).expect("round 2: the op that read the program ahead");
    let n2 = two.names().count();
    let sinks2 = sinks(n2);
    let finished = two.finish_watched(Arc::new(AtomicBool::new(true)), sinks2.clone());
    assert!(sinks2.iter().all(|s| !s.reading().complete), "round 2 was cancelled");
    batch.land(finished);
    drop(batch); // the UI drops the whole batch on Cancel: no command is made
    assert_eq!(paths(&world), before, "round 1's path did not reach the world");
    assert_eq!((status(&world, "Face1"), status(&world, "Contour1")), (OpStatus::Stale, OpStatus::Stale));
    assert_eq!(history.done_len(), done, "no history entry");
}
