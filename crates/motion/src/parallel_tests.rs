//! #4444 part 2 pins: the parts of one generation give the same output,
//! the same refusal and the same progress count on 1 thread and on N.
//! Gate map: `camcraft-motion` lib tests (quick tier).

use super::*;
use crate::geo2d::{Loop, Point2, Region};
use std::sync::atomic::AtomicBool;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sq(x0: f64, y0: f64, s: f64) -> Loop {
    Loop::new(vec![p(x0, y0), p(x0 + s, y0), p(x0 + s, y0 + s), p(x0, y0 + s)]).expect("square")
}

/// A 60 mm plate with two square holes and an L-shaped notch area.
fn fixture() -> Region {
    let l = Loop::new(vec![p(70.0, 0.0), p(110.0, 0.0), p(110.0, 15.0), p(85.0, 15.0), p(85.0, 40.0), p(70.0, 40.0)]).expect("L");
    Region::new(vec![sq(0.0, 0.0, 60.0), sq(10.0, 10.0, 12.0), sq(35.0, 30.0, 15.0), l]).expect("region")
}

/// The pool of `n` threads the test runs in, so the result does not hang
/// on the machine's core count.
fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("pool")
}

/// The offset rings of the fixture: each one an independent part, the way
/// the Z levels and region pieces of a kernel plan are.
fn rings(threads: usize) -> Result<Vec<Region>, GenError> {
    rings_scoped(threads, None, None)
}

/// [`rings`] on a generation thread that has the cancel flag and the
/// progress sink of the caller installed (the pool's thread calls the
/// parts, as a batch job does).
fn rings_scoped(threads: usize, flag: Option<Arc<AtomicBool>>, sink: Option<Arc<crate::progress::Progress>>) -> Result<Vec<Region>, GenError> {
    let area = fixture();
    let steps: Vec<f64> = (1..=24).map(|k| -0.75 * f64::from(k)).collect();
    pool(4).install(|| {
        let _cancel = flag.map(crate::cancel::Scope::install);
        let _progress = sink.map(crate::progress::Scope::install);
        map_parts_with(threads, &steps, |d| {
            crate::cancel::check()?;
            Ok(area.offset(*d)?)
        })
    })
}

#[test]
fn one_thread_and_n_threads_give_the_same_parts_in_input_order() {
    let one = rings(1).expect("serial");
    assert_eq!(one.len(), 24);
    assert!(one.iter().any(|r| r.loops().is_empty()), "the fixture runs out of material: empty parts are in the comparison too");
    for n in [0, 2, 3, 4, 7] {
        assert_eq!(rings(n).expect("threaded"), one, "{n} threads");
    }
}

#[test]
fn the_refusal_is_the_lowest_failing_part_for_any_thread_count() {
    let items: Vec<usize> = (0..40).collect();
    for n in 1..=6 {
        let r = pool(6).install(|| {
            map_parts_with(n, &items, |&i| if i == 7 || i == 23 { Err(GenError::Invalid(format!("part {i}"))) } else { Ok(i) })
        });
        assert_eq!(r, Err(GenError::Invalid("part 7".into())), "{n} threads");
    }
}

#[test]
fn a_panic_in_one_part_is_one_clean_refusal() {
    let items: Vec<usize> = (0..12).collect();
    for n in [1, 4] {
        let r = pool(4).install(|| {
            map_parts_with(n, &items, |&i| {
                if i == 9 {
                    panic!("a test part fails");
                }
                Ok(i)
            })
        });
        assert_eq!(r, Err(GenError::Invalid(PART_PANICKED.into())), "{n} threads");
    }
    // An earlier refusal still comes first: the serial order.
    let r = pool(4).install(|| {
        map_parts_with(4, &items, |&i| match i {
            2 => Err(GenError::Empty("part 2".into())),
            9 => panic!("a test part fails"),
            _ => Ok(i),
        })
    });
    assert_eq!(r, Err(GenError::Empty("part 2".into())));
}

#[test]
fn the_callers_cancel_flag_stops_the_threaded_parts() {
    let flag = Arc::new(AtomicBool::new(true));
    for n in [1, 4] {
        assert_eq!(rings_scoped(n, Some(Arc::clone(&flag)), None), Err(GenError::Cancelled), "{n} threads");
    }
}

#[test]
fn every_worker_thread_sees_the_callers_cancel_flag() {
    // The caller's own thread runs one group; the others run on workers.
    // Each part reports what it sees, so a worker without the flag shows.
    let items: Vec<usize> = (0..24).collect();
    let flag = Arc::new(AtomicBool::new(true));
    let seen = pool(4).install(|| {
        let _cancel = crate::cancel::Scope::install(Arc::clone(&flag));
        map_parts_with(4, &items, |_| Ok(crate::cancel::requested()))
    });
    assert_eq!(seen, Ok(vec![true; 24]));
}

#[test]
fn the_parts_after_a_failed_part_are_skipped() {
    // Part 0 fails at once; each later part takes 5 ms. Without the skip
    // the 3 other groups of 10 run all 30 of their parts.
    let items: Vec<usize> = (0..40).collect();
    let ran = AtomicUsize::new(0);
    let r = pool(6).install(|| {
        map_parts_with(4, &items, |&i| {
            if i == 0 {
                return Err(GenError::Empty("part 0".into()));
            }
            ran.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(5));
            Ok(i)
        })
    });
    assert_eq!(r, Err(GenError::Empty("part 0".into())));
    assert!(ran.load(Ordering::SeqCst) <= 15, "{} later parts ran", ran.load(Ordering::SeqCst));
}

#[test]
fn the_callers_progress_counts_every_part_and_changes_no_output() {
    let mut seen = Vec::new();
    for n in [1, 4] {
        let sink = Arc::new(crate::progress::Progress::new());
        sink.add_total(24);
        let out = rings_scoped(n, None, Some(Arc::clone(&sink))).expect("rings");
        let r = sink.reading();
        assert_eq!((r.steps, r.total), (24, 24), "{n} threads: one step per part, on the caller's sink");
        seen.push(out);
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn at_most_the_limit_of_parts_run_at_one_time() {
    // Counts that do not divide by the limit: a group size rounded down
    // would make one group more than the limit.
    for (count, limit) in [(7, 2), (13, 2), (25, 2), (25, 3)] {
        let now = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let items: Vec<usize> = (0..count).collect();
        let out = pool(6).install(|| {
            map_parts_with(limit, &items, |&i| {
                let k = now.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(k, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(5));
                now.fetch_sub(1, Ordering::SeqCst);
                Ok(i)
            })
        });
        assert_eq!(out, Ok(items), "{count} parts, limit {limit}");
        let peak = peak.load(Ordering::SeqCst);
        assert!(peak <= limit, "{count} parts, limit {limit}: peak {peak}");
    }
}

/// Wait until `ready` holds, for at most 10 s, so that a test whose
/// schedule goes wrong fails by its assertion and never hangs. True when
/// `ready` held in time.
fn wait_for(ready: impl Fn() -> bool) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !ready() {
        if std::time::Instant::now() > end {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    true
}

#[test]
fn parallel_parts_really_overlap() {
    // #4444 S1: an upper bound alone also passes when every part runs on
    // one thread. Here each part waits for the other to start: two parts
    // on a pool of two meet; a serial run would time out and fail.
    let started = AtomicUsize::new(0);
    let met = pool(2).install(|| {
        map_parts_with(2, &[0_usize, 1], |_| {
            started.fetch_add(1, Ordering::SeqCst);
            Ok(wait_for(|| started.load(Ordering::SeqCst) == 2))
        })
    });
    assert_eq!(met, Ok(vec![true, true]), "both parts were in the calculation at one time");
}

#[test]
fn cancel_after_first_completed_part_stops_work() {
    // #4444 S1: a cancel that comes during the work, not before it. Part 0
    // completes and then sets the caller's flag (as the UI's Cancel does);
    // each other part is held until then and checks the flag first, so no
    // other part completes and the result is a refusal with no parts.
    let items: Vec<usize> = (0..24).collect();
    for n in [1, 4] {
        let flag = Arc::new(AtomicBool::new(false));
        let completed = AtomicUsize::new(0);
        let r = pool(4).install(|| {
            let _cancel = crate::cancel::Scope::install(Arc::clone(&flag));
            map_parts_with(n, &items, |&i| {
                if i != 0 {
                    wait_for(crate::cancel::requested);
                }
                crate::cancel::check_inner()?;
                completed.fetch_add(1, Ordering::SeqCst);
                if i == 0 {
                    flag.store(true, Ordering::SeqCst);
                }
                Ok(i)
            })
        });
        assert_eq!(r, Err(GenError::Cancelled), "{n} threads");
        assert_eq!(completed.load(Ordering::SeqCst), 1, "{n} threads: only the first part completed");
    }
}

#[test]
fn an_empty_list_gives_no_parts() {
    let none: [u8; 0] = [];
    assert_eq!(map_parts_with(4, &none, |&b| Ok(b)), Ok(Vec::new()));
}

#[test]
fn a_single_batch_map_job_keeps_the_part_thread_pool() {
    let out = pool(4).install(|| batch_map(vec![7], |ix, job| (ix, job, in_batch(), effective_threads(4))));
    assert_eq!(out, [(0, 7, false, 4)], "a singleton keeps its parts eligible for all four threads");
}

/// #4444 S7a: each job of a multi-job round is a batch task (its parts run on
/// its own thread), the results come in input order, and the mark of the
/// thread ends with its scope, also on an unwind.
#[test]
fn a_batch_task_runs_its_parts_on_its_own_thread_and_the_mark_ends_with_it() {
    let before = batch_tasks_run();
    let out = pool(4).install(|| {
        batch_map((0..8).collect::<Vec<usize>>(), |ix, job| {
            let me = std::thread::current().id();
            let parts = map_parts_with(4, &[1, 2, 3, 4], |_| Ok(std::thread::current().id() == me));
            (ix, job, in_batch(), parts)
        })
    });
    assert!(batch_tasks_run() >= before + 8, "each job is a batch task");
    for (i, (ix, job, marked, parts)) in out.into_iter().enumerate() {
        assert_eq!((ix, job, marked), (i, i, true), "input order, marked");
        assert_eq!(parts, Ok(vec![true; 4]), "job {i}: its parts on its own thread");
    }
    assert!(!in_batch(), "the caller is no batch task");
    {
        let _outer = BatchScope::install();
        {
            let _inner = BatchScope::install();
        }
        assert!(in_batch(), "the inner scope gives back the outer mark");
    }
    assert!(!in_batch(), "the mark ends with its scope");
    let unwound = catch_unwind(|| {
        let _s = BatchScope::install();
        panic!("test: a batch task panics");
    });
    assert!(unwound.is_err() && !in_batch(), "an unwind ends the mark");
    assert_eq!(effective_threads(4), 4.min(rayon::current_num_threads().max(1)), "outside a batch: the limit");
    let _s = BatchScope::install();
    assert_eq!(effective_threads(4), 1, "inside a batch: one thread");
}
