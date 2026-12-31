//! The full-width marks as independent work items (#4444): any order of
//! the work gives the same guide as the serial loop, bit for bit; a runner
//! that loses or reorders a result is refused by name; the caller's check
//! stops the work with its own refusal.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::guide_kit::{around, circle, outline, p, pocket, rect};
use camcraft_pathkernel::guide::{
    Circle, GuideChoice, GuidePlanner, GuideSet, PARTS_OUT_OF_ORDER, PartRunner, RingPlanner, RingRef, RingsChoice, SerialParts, WidthPart,
    WidthWork,
};
use camcraft_pathkernel::{KernelRegion, Refusal, Stage, Verdict};

const TOL: f64 = 1e-3;

fn rings(reference: RingRef, first: f64, step: f64, count: Option<u32>) -> GuideChoice {
    GuideChoice::Rings(RingsChoice::new(reference, first, step, None, count).unwrap())
}

/// The cases of the ring planner: disc, waist (full-width stretches and
/// clean-up rings), clean-up rings, a ring count, rings that end at the
/// stock edge, an open ring in a bay, exact circle rings, and a refusal.
fn cases() -> Vec<(&'static str, KernelRegion, GuideChoice)> {
    let disc = || pocket(circle(0.0, 0.0, 20.0, 256), vec![], 3.0);
    let waist = || pocket(outline(&[circle(-25.0, 0.0, 15.0, 192), circle(25.0, 0.0, 15.0, 192), rect(-12.0, -4.0, 12.0, 4.0)]), vec![], 2.0);
    let bay = vec![p(-20.0, -10.0), p(-3.0, -10.0), p(-3.0, 6.0), p(3.0, 6.0), p(3.0, -10.0), p(20.0, -10.0), p(20.0, 10.0), p(-20.0, 10.0)];
    let circ = Circle::new(p(0.0, 0.0), 17.0).unwrap();
    vec![
        ("disc", disc(), rings(RingRef::Boundary, 0.0, 4.0, None)),
        ("disc clean-up", disc(), rings(RingRef::Boundary, 0.0, 6.0, None)),
        ("disc count", disc(), rings(RingRef::Boundary, 0.0, 6.0, Some(1))),
        ("waist", waist(), rings(RingRef::Boundary, 0.0, 3.0, None)),
        ("waist part", waist(), rings(RingRef::Part, 0.0, 3.0, None)),
        ("stock edge", around(rect(0.0, 0.0, 20.0, 20.0), rect(-20.0, -10.0, 40.0, 30.0), 4.0), rings(RingRef::Part, 0.0, 2.0, None)),
        ("open ring", around(bay, rect(-30.0, -12.0, 30.0, 18.0), 1.0), rings(RingRef::Part, 0.0, 1.5, None)),
        ("circle", disc(), GuideChoice::Rings(RingsChoice::new(RingRef::Boundary, 0.0, 2.0, Some(circ), None).unwrap())),
        ("no ring", disc(), rings(RingRef::Boundary, 18.0, 2.0, Some(1))),
    ]
}

/// FNV-1a over the debug text of a result: `{:?}` of an f64 is the
/// shortest text that reads back to the same bits.
fn digest(v: &Result<Verdict<GuideSet>, Refusal>) -> u64 {
    format!("{v:?}").bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Runs the items from the last to the first (the reverse completion
/// order of a parallel run), then gives them back in input order with the
/// refusal of the lowest failing item.
struct Reverse;

impl PartRunner for Reverse {
    fn run<'c>(&self, n: usize, part: &WidthWork<'_, 'c>) -> Result<Vec<WidthPart<'c>>, Refusal> {
        let mut done: Vec<Result<WidthPart<'c>, Refusal>> = (0..n).rev().map(part).collect();
        done.reverse();
        done.into_iter().collect()
    }
}

/// Breaks the contract: swaps the first two results.
struct Swapped;

impl PartRunner for Swapped {
    fn run<'c>(&self, n: usize, part: &WidthWork<'_, 'c>) -> Result<Vec<WidthPart<'c>>, Refusal> {
        let mut done = SerialParts.run(n, part)?;
        if done.len() >= 2 {
            done.swap(0, 1);
        }
        Ok(done)
    }
}

/// Breaks the contract: loses the last result.
struct Short;

impl PartRunner for Short {
    fn run<'c>(&self, n: usize, part: &WidthWork<'_, 'c>) -> Result<Vec<WidthPart<'c>>, Refusal> {
        let mut done = SerialParts.run(n, part)?;
        done.pop();
        Ok(done)
    }
}

/// Counts the caller checks and refuses from check number `stop` on.
struct Stop {
    calls: AtomicUsize,
    stop: usize,
}

const STOPPED: &str = "the caller stopped the work";

impl PartRunner for Stop {
    fn run<'c>(&self, n: usize, part: &WidthWork<'_, 'c>) -> Result<Vec<WidthPart<'c>>, Refusal> {
        SerialParts.run(n, part)
    }

    fn check(&self) -> Result<(), Refusal> {
        if self.calls.fetch_add(1, Ordering::SeqCst) >= self.stop {
            return Err(Refusal::new(Stage::Guide, STOPPED));
        }
        Ok(())
    }
}

#[test]
fn any_order_of_the_work_gives_the_serial_guide_bit_for_bit() {
    for (name, r, g) in cases() {
        let serial = RingPlanner.guide(&r, &g, TOL);
        assert_eq!(RingPlanner.guide_parts(&r, &g, TOL, &SerialParts), serial, "{name}: the serial runner");
        assert_eq!(RingPlanner.guide_parts(&r, &g, TOL, &Reverse), serial, "{name}: reverse completion order");
        assert_eq!(digest(&RingPlanner.guide_parts(&r, &g, TOL, &Reverse)), digest(&serial), "{name}: same text, same bits");
    }
}

/// The exact circle rings (`helix.rs`) run their marks serially and do
/// not use the runner.
const SERIAL_ONLY: &str = "circle";

/// The cases whose guide has two ring indices or more, so that a swapped
/// or lost result is a real break of the order (#4444 S6: the swap check
/// above must not pass because every case has one item only).
const MANY_RINGS: [&str; 6] = ["disc", "disc clean-up", "waist", "waist part", "stock edge", "open ring"];

#[test]
fn a_runner_that_loses_or_reorders_a_result_is_refused_by_name() {
    for (name, r, g) in cases() {
        let Ok(serial) = RingPlanner.guide(&r, &g, TOL) else {
            continue;
        };
        let swapped = RingPlanner.guide_parts(&r, &g, TOL, &Swapped);
        let short = RingPlanner.guide_parts(&r, &g, TOL, &Short);
        if name == SERIAL_ONLY {
            assert_eq!((swapped, short), (Ok(serial.clone()), Ok(serial)), "{name}: the runner is not used");
            continue;
        }
        // Two ring indices or more give two work items or more.
        let many = serial.out().is_some_and(|s| s.curves().iter().any(|c| c.k() >= 1));
        assert_eq!(many, MANY_RINGS.contains(&name), "{name}: the cases of two ring indices or more");
        if many {
            assert_eq!(swapped.unwrap_err().reason(), PARTS_OUT_OF_ORDER, "{name}: swapped results");
        } else {
            assert_eq!(swapped, Ok(serial), "{name}: one item has no order to break");
        }
        assert_eq!(short.unwrap_err().reason(), PARTS_OUT_OF_ORDER, "{name}: a lost result");
    }
}

#[test]
fn the_callers_check_runs_once_per_ring_and_its_refusal_stops_the_work() {
    for (name, r, g) in cases() {
        let Ok(serial) = RingPlanner.guide(&r, &g, TOL) else {
            continue;
        };
        let Some(set) = serial.out() else {
            continue;
        };
        let open = Stop { calls: AtomicUsize::new(0), stop: usize::MAX };
        assert_eq!(RingPlanner.guide_parts(&r, &g, TOL, &open), Ok(serial.clone()), "{name}: a check that passes changes nothing");
        let shut = Stop { calls: AtomicUsize::new(0), stop: 0 };
        let stopped = RingPlanner.guide_parts(&r, &g, TOL, &shut);
        if name == SERIAL_ONLY {
            assert_eq!((open.calls.load(Ordering::SeqCst), stopped), (0, Ok(serial.clone())), "{name}: the runner is not used");
            continue;
        }
        assert_eq!(open.calls.load(Ordering::SeqCst), set.curves().len(), "{name}: one check per ring");
        assert_eq!(stopped.unwrap_err().reason(), STOPPED, "{name}: the caller's refusal");
        assert_eq!(shut.calls.load(Ordering::SeqCst), 1, "{name}: no ring after the refusal");
    }
}

const REASONS: [&str; 4] = ["item 0 fails", "item 1 fails", "item 2 fails", "item 3 fails"];

/// A work item that refuses with the reason of its index.
fn fails<'c>(i: usize) -> Result<WidthPart<'c>, Refusal> {
    Err(Refusal::new(Stage::Guide, REASONS[i]))
}

#[test]
fn the_lowest_failing_item_gives_the_refusal_in_any_run_order() {
    let calls = AtomicUsize::new(0);
    let work = |i: usize| {
        calls.fetch_add(1, Ordering::SeqCst);
        fails(i)
    };
    // The serial runner stops at the first refusal.
    assert_eq!(SerialParts.run(4, &work).unwrap_err().reason(), REASONS[0]);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    // A run that finishes the last item first still gives item 0's refusal.
    calls.store(0, Ordering::SeqCst);
    assert_eq!(Reverse.run(4, &work).unwrap_err().reason(), REASONS[0]);
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    // No item: no work and no result.
    assert_eq!(SerialParts.run(0, &work).map(|v| v.len()), Ok(0));
}
