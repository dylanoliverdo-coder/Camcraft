//! #4444 S6 pins of the motion runner of the kernel's guide work: the same
//! guide as the serial kernel, bit for bit, for each thread limit, pool
//! size and completion order; the refusal of the lowest failing item; a
//! cancel gives no guide; a panic is refused by name; the thread and
//! window bounds hold; the browser build runs serially.
//! Gate map: camcraft-motion lib tests (quick tier).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use camcraft_pathkernel::guide::{GuidePlanner, RingRef, RingsChoice, SerialParts};
use camcraft_pathkernel::{Bounds, MaterialSide, ToolShape, WorkPlane, region};
use rayon::prelude::*;

use super::*;
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::selection_of_area;

const TOL: f64 = 1e-3;
/// The tool radius of the cases (mm).
const R: f64 = 3.0;
const BUSY: &str = "a later item refused first";
const SLOW: &str = "the first item refused last";

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sq(x0: f64, y0: f64, s: f64) -> Loop {
    Loop::new(vec![p(x0, y0), p(x0 + s, y0), p(x0 + s, y0 + s), p(x0, y0 + s)]).expect("square")
}

fn disc(r: f64) -> Loop {
    let n = 128_u32;
    let pts = (0..n).map(|i| f64::from(i) * std::f64::consts::TAU / f64::from(n)).map(|a| p(r * a.cos(), r * a.sin()));
    Loop::new(pts.collect()).expect("disc")
}

/// Two 20 mm lobes joined by a 10 mm neck: full-width stretches.
fn waist() -> Loop {
    let pts = [(0.0, 0.0), (20.0, 0.0), (20.0, 5.0), (26.0, 5.0), (26.0, 0.0), (46.0, 0.0), (46.0, 20.0), (26.0, 20.0), (26.0, 15.0), (20.0, 15.0), (20.0, 20.0), (0.0, 20.0)];
    Loop::new(pts.iter().map(|&(x, y)| p(x, y)).collect()).expect("waist")
}

fn kernel(loops: Vec<Loop>) -> KernelRegion {
    let a = Region::new(loops).expect("area");
    let stock = Region::new(vec![sq(-60.0, -60.0, 120.0)]).expect("stock");
    let bounds = Bounds::new(Some(stock), Region::empty(), 0.0, -5.0).expect("bounds");
    let plane = WorkPlane::setup_xy(0.0).expect("plane");
    let tool = ToolShape::disc(R, 0.0, true, 20.0).expect("tool");
    region(&selection_of_area(&a).expect("selection"), MaterialSide::Inside, &bounds, plane, tool, 0.0).expect("region")
}

fn rings(step: f64, count: Option<u32>) -> GuideChoice {
    GuideChoice::Rings(RingsChoice::new(RingRef::Boundary, 0.0, step, None, count).expect("rings"))
}

/// The cases: a disc, a square round an island, a waist, one ring only.
fn cases() -> Vec<(&'static str, KernelRegion, GuideChoice)> {
    vec![
        ("disc", kernel(vec![disc(20.0)]), rings(2.0, None)),
        ("island", kernel(vec![sq(0.0, 0.0, 40.0), sq(15.0, 15.0, 10.0)]), rings(2.0, None)),
        ("waist", kernel(vec![waist()]), rings(1.5, None)),
        ("one ring", kernel(vec![disc(20.0)]), rings(2.0, Some(1))),
    ]
}

/// A big disc with many ring indices (many windows).
fn big() -> (KernelRegion, GuideChoice) {
    (kernel(vec![disc(40.0)]), rings(1.0, None))
}

fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("pool")
}

/// A [`ThreadedParts`] with a hook before each work item and one after it.
struct Hook<'b, B, A> {
    inner: ThreadedParts<'b>,
    before: B,
    after: A,
}

impl<B, A> PartRunner for Hook<'_, B, A>
where
    B: Fn(usize) -> Result<(), Refusal> + Sync,
    A: Fn(usize) + Sync,
{
    fn run<'c>(&self, n: usize, part: &WidthWork<'_, 'c>) -> Result<Vec<WidthPart<'c>>, Refusal> {
        let wrapped = |i: usize| {
            (self.before)(i).and_then(|()| part(i)).inspect(|_| (self.after)(i))
        };
        self.inner.run(n, &wrapped)
    }

    fn check(&self) -> Result<(), Refusal> {
        self.inner.check()
    }
}

fn hook<B, A>(threads: usize, before: B, after: A) -> Hook<'static, B, A>
where
    B: Fn(usize) -> Result<(), Refusal> + Sync,
    A: Fn(usize) + Sync,
{
    Hook { inner: ThreadedParts::new(threads), before, after }
}

/// `Ok` after a side effect of a hook (its value is not read).
fn then_ok<T>(_: T) -> Result<(), Refusal> {
    Ok(())
}

/// The number of work items of a guide call (one per ring index).
fn items(r: &KernelRegion, g: &GuideChoice) -> usize {
    let n = AtomicUsize::new(0);
    let count = hook(1, |i| then_ok(n.fetch_max(i + 1, Ordering::SeqCst)), |_| ());
    assert!(RingPlanner.guide_parts(r, g, TOL, &count).is_ok());
    n.load(Ordering::SeqCst)
}

/// Waits until `cond` holds, at most 5 s (a bound, not a timing).
fn wait_for(cond: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while !cond() {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    true
}

#[test]
fn parallel_ring_marks_match_serial_for_each_thread_limit_and_pool() {
    for (name, r, g) in cases() {
        let serial = RingPlanner.guide(&r, &g, TOL);
        assert!(serial.as_ref().is_ok_and(|v| v.out().is_some()), "{name}: the case gives a guide");
        let n = items(&r, &g);
        assert!(if name == "one ring" { n == 1 } else { n >= 3 }, "{name}: {n} work items");
        for size in [1, 2, 4, 8] {
            for threads in [0, 1, 2, 3, 4, 8] {
                let run = pool(size).install(|| ring_guide(&r, &g, TOL, threads));
                assert_eq!(run, Ok(serial.clone()), "{name}: pool {size}, {threads} threads");
            }
        }
    }
}

#[test]
fn any_completion_order_gives_the_serial_guide_bit_for_bit() {
    for (name, r, g) in cases() {
        let serial = RingPlanner.guide(&r, &g, TOL);
        let n = items(&r, &g);
        // Earlier items wait longer, so later items end first; then a
        // shuffled order.
        let nap = |ms: usize| {
            std::thread::sleep(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
            Ok(())
        };
        let reverse = hook(4, |i: usize| nap(n.saturating_sub(i)), |_| ());
        let shuffled = hook(3, |i: usize| nap((i * 7) % 5), |_| ());
        let (a, b) = pool(4).install(|| (RingPlanner.guide_parts(&r, &g, TOL, &reverse), RingPlanner.guide_parts(&r, &g, TOL, &shuffled)));
        assert_eq!(a, serial, "{name}: reverse completion order");
        assert_eq!(b, serial, "{name}: shuffled completion order");
        assert_eq!(format!("{a:?}"), format!("{serial:?}"), "{name}: same text, same bits");
    }
}

#[test]
fn earlier_ring_refusal_wins_when_it_finishes_last() {
    let (r, g) = big();
    for threads in [1, 2, 4] {
        let later = AtomicBool::new(false);
        let runner = hook(
            threads,
            |i| match i {
                0 => {
                    // Serially item 2 never starts: do not wait for it.
                    if threads > 1 {
                        wait_for(|| later.load(Ordering::SeqCst));
                    }
                    Err(Refusal::new(Stage::Guide, SLOW))
                }
                2 => {
                    later.store(true, Ordering::SeqCst);
                    Err(Refusal::new(Stage::Guide, BUSY))
                }
                _ => Ok(()),
            },
            |_| (),
        );
        let got = pool(4).install(|| RingPlanner.guide_parts(&r, &g, TOL, &runner));
        assert_eq!(got.map_err(|e| e.reason()), Err(SLOW), "{threads} threads: the serial refusal");
        assert_eq!(later.load(Ordering::SeqCst), threads > 1, "{threads} threads: the later item refused first");
    }
}

#[test]
fn the_lowest_failing_item_gives_the_refusal_and_no_item_is_lost() {
    fn fails<'c>(i: usize) -> Result<WidthPart<'c>, Refusal> {
        const REASONS: [&str; 3] = ["item 0", "item 1", "item 2"];
        Err(Refusal::new(Stage::Guide, REASONS.get(i).copied().unwrap_or("later")))
    }
    for threads in [0, 1, 2, 4] {
        let runner = ThreadedParts::new(threads);
        let all = pool(4).install(|| runner.run(3, &fails));
        assert_eq!(all.map(|v| v.len()).map_err(|e| e.reason()), Err("item 0"), "{threads} threads");
        assert_eq!(runner.run(0, &fails).map(|v| v.len()), Ok(0), "{threads} threads: no item, no work");
        assert_eq!(runner.run(1, &fails).map(|v| v.len()).map_err(|e| e.reason()), Err("item 0"), "{threads} threads: one item");
    }
}

#[test]
fn cancel_after_first_completed_part_stops_work() {
    let (r, g) = big();
    let n = items(&r, &g);
    for threads in [1, 2, 4] {
        let flag = Arc::new(AtomicBool::new(false));
        let started = AtomicUsize::new(0);
        let runner = hook(threads, |_| then_ok(started.fetch_add(1, Ordering::SeqCst)), |i| _ = i == 0 && flag.swap(true, Ordering::SeqCst));
        let got = pool(4).install(|| {
            let _s = crate::cancel::Scope::install(Arc::clone(&flag));
            RingPlanner.guide_parts(&r, &g, TOL, &runner)
        });
        assert_eq!(got.map_err(|e| e.reason()), Err(PARTS_CANCELLED), "{threads} threads: no guide");
        let s = started.load(Ordering::SeqCst);
        if threads == 1 {
            assert_eq!(s, 1, "serially no item starts after the cancel");
        }
        assert!(s <= threads * WINDOW_PER_THREAD && s < n, "{threads} threads: {s} of {n} items started");
    }
}

#[test]
fn a_set_cancel_flag_gives_no_guide() {
    let (r, g) = big();
    for threads in [0, 1, 4] {
        let flag = Arc::new(AtomicBool::new(true));
        let got = pool(4).install(|| {
            let _s = crate::cancel::Scope::install(Arc::clone(&flag));
            ring_guide(&r, &g, TOL, threads)
        });
        assert_eq!(got, Err(GenError::Cancelled), "{threads} threads");
    }
    // A cancel that a work item sees also ends the call with no guide.
    let flag = Arc::new(AtomicBool::new(false));
    let runner = hook(2, |i| then_ok(i == 3 && flag.swap(true, Ordering::SeqCst)), |_| ());
    let guide = pool(4).install(|| {
        let _s = crate::cancel::Scope::install(Arc::clone(&flag));
        (RingPlanner.guide_parts(&r, &g, TOL, &runner), crate::cancel::check_inner())
    });
    assert_eq!((guide.0.map_err(|e| e.reason()).map(|_| ()), guide.1), (Err(PARTS_CANCELLED), Err(GenError::Cancelled)));
}

#[test]
fn a_panic_in_one_item_is_refused_by_name() {
    let (r, g) = big();
    for threads in [1, 2, 4] {
        let runner = hook(threads, |i| if i == 2 { panic!("test: a work item panics") } else { Ok(()) }, |_| ());
        let got = pool(4).install(|| RingPlanner.guide_parts(&r, &g, TOL, &runner));
        assert_eq!(got.map_err(|e| (e.stage(), e.reason())).map(|_| ()), Err((Stage::Guide, PARTS_PANICKED)), "{threads} threads");
    }
}

#[test]
fn at_most_the_limit_of_items_run_at_one_time_and_they_overlap() {
    let (r, g) = big();
    for (threads, size) in [(1, 8), (2, 8), (3, 8), (0, 4)] {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let runner = hook(
            threads,
            |_| {
                let k = now.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(k, Ordering::SeqCst);
                // Hold the item until a second one runs (bounded wait).
                if threads != 1 {
                    wait_for(|| most.load(Ordering::SeqCst) >= 2);
                }
                Ok(())
            },
            |_| {
                now.fetch_sub(1, Ordering::SeqCst);
            },
        );
        let got = pool(size).install(|| RingPlanner.guide_parts(&r, &g, TOL, &runner));
        assert_eq!(got, RingPlanner.guide(&r, &g, TOL), "{threads} threads: same guide");
        let bound = if threads == 0 { size } else { threads };
        let m = most.load(Ordering::SeqCst);
        assert!(m <= bound, "{threads} threads: {m} items at one time");
        assert_eq!(m >= 2, threads != 1, "{threads} threads: items overlap");
    }
}

#[test]
fn an_item_starts_only_when_the_windows_before_it_are_done() {
    let (r, g) = big();
    let n = items(&r, &g);
    for threads in [2, 3] {
        let len = threads * WINDOW_PER_THREAD;
        let done = AtomicUsize::new(0);
        let early = AtomicUsize::new(0);
        let runner = hook(
            threads,
            |i| {
                if done.load(Ordering::SeqCst) < (i / len) * len {
                    early.fetch_add(1, Ordering::SeqCst);
                }
                Ok(())
            },
            |_| {
                done.fetch_add(1, Ordering::SeqCst);
            },
        );
        let got = pool(8).install(|| RingPlanner.guide_parts(&r, &g, TOL, &runner));
        assert!(got.is_ok() && n > 2 * len, "{threads} threads: {n} items, more than two windows");
        assert_eq!(early.load(Ordering::SeqCst), 0, "{threads} threads: no item before its window");
    }
}

#[test]
fn the_callers_progress_counts_each_item_and_changes_no_output() {
    for (name, r, g) in cases() {
        let n = u64::try_from(items(&r, &g)).expect("count");
        let sink = Arc::new(crate::progress::Progress::new());
        let got = pool(4).install(|| {
            let _s = crate::progress::Scope::install(Arc::clone(&sink));
            ring_guide(&r, &g, TOL, 0)
        });
        assert_eq!(got, Ok(RingPlanner.guide(&r, &g, TOL)), "{name}");
        let reading = sink.reading();
        assert_eq!((reading.total, reading.steps), (n, n), "{name}: one announced step per item");
    }
}

#[test]
fn nested_in_a_batch_each_call_gives_the_serial_guide() {
    let all = cases();
    let serial: Vec<_> = all.iter().map(|(_, r, g)| RingPlanner.guide(r, g, TOL)).collect();
    let batch: Vec<_> = pool(4).install(|| all.par_iter().map(|(_, r, g)| ring_guide(r, g, TOL, 0)).collect());
    assert_eq!(batch, serial.into_iter().map(Ok).collect::<Vec<_>>());
}

#[test]
fn the_browser_build_runs_serially_on_the_callers_thread() {
    assert_eq!((threads_for(4, true, false), threads_for(0, true, false)), (1, 1), "wasm32: no threads");
    assert_eq!((threads_for(4, false, false), threads_for(0, false, false)), (4, 0), "native: the limit");
    // The serial run (one thread, the browser's) runs each item on the
    // caller's thread and gives the serial guide.
    let (r, g) = big();
    let caller = std::thread::current().id();
    let away = AtomicUsize::new(0);
    let runner = hook(1, |_| then_ok(std::thread::current().id() != caller && away.fetch_add(1, Ordering::SeqCst) < usize::MAX), |_| ());
    assert_eq!(RingPlanner.guide_parts(&r, &g, TOL, &runner), RingPlanner.guide_parts(&r, &g, TOL, &SerialParts));
    assert_eq!(away.load(Ordering::SeqCst), 0);
}

#[test]
fn the_kernel_check_inside_an_item_sees_the_cancel() {
    let (r, g) = big();
    let flag = Arc::new(AtomicBool::new(false));
    let finished = AtomicUsize::new(0);
    let runner = hook(1, |i| then_ok(i == 1 && flag.swap(true, Ordering::SeqCst)), |_| _ = finished.fetch_add(1, Ordering::SeqCst));
    let _s = crate::cancel::Scope::install(Arc::clone(&flag));
    let got = RingPlanner.guide_parts(&r, &g, TOL, &runner);
    assert_eq!((got.map_err(|e| e.reason()).map(|_| ()), finished.load(Ordering::SeqCst)), (Err(PARTS_CANCELLED), 1), "item 1 stops inside");
}

#[path = "kernel_budget_tests.rs"]
mod budget;
