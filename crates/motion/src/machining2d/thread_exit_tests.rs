//! Pins of the run past the exit of a through hole (#9142): the helix starts at the exit or under it for each start count, and a shorter stated break-through is named.
//!
//! Provenance: our own checks of [`super::thread_exit_law`], read off the
//! moves of the ride.

use crate::cl::{ThreadHand, Toolpath};
use crate::units::Unit;

use super::thread_exit_law::{thread_bottom_exit_note, thread_exit_note};
use super::thread_mill::{thread_mill, ThreadParams};
use super::thread_passes::MAX_THREAD_STARTS;
use super::thread_tests::params;
use super::ThreadPasses;

/// A through hole of the 1.5 mm pitch fixture, `starts` starts.
fn through(rows: u32, hand: ThreadHand, starts: u8, run: Option<f64>) -> ThreadParams {
    let base = params(rows, false, hand, true);
    let mut p = ThreadParams {
        passes: ThreadPasses { starts, ..base.passes },
        // A long lead needs room over the top to run out.
        clearance_z: 200.0,
        through_run: run,
        ..base
    };
    p.holes[0].through = true;
    p
}

/// How far above the exit the helix starts: the lowest end of the arcs
/// about the hole's axis, less the exit.
fn above_exit(p: &ThreadParams) -> f64 {
    let path: Toolpath = thread_mill(p).expect("a through thread");
    let c = p.holes[0].xy;
    let low = path
        .moves
        .iter()
        .filter(|m| m.arc.is_some_and(|a| (a.center.x - c.x).hypot(a.center.y - c.y) < 1e-9))
        .filter(|m| (m.to.z - m.from.z).abs() > 1e-9)
        .map(|m| m.from.z.min(m.to.z))
        .fold(f64::INFINITY, f64::min);
    low - p.holes[0].floor_z
}

#[test]
fn each_start_count_is_threaded_to_the_exit_by_default() {
    for rows in [1, 4] {
        for hand in ThreadHand::ALL {
            for starts in 1..=MAX_THREAD_STARTS {
                let p = through(rows, hand, starts, None);
                let at = above_exit(&p);
                assert!(at < 1e-5, "{rows} rows, {hand:?}, {starts} starts: the helix starts {at} above the exit");
                assert_eq!(thread_exit_note(&p, Unit::Millimeters), None);
            }
        }
    }
}

/// How far above the exit the helix of each start begins. The starts are
/// told apart by the angle at which a ride joins its helix, `360 / starts`
/// degrees from one to the next, so one start that stops high is seen next
/// to others that do not.
fn above_exit_per_start(p: &ThreadParams) -> std::collections::BTreeMap<i64, f64> {
    let path: Toolpath = thread_mill(p).expect("a through thread");
    let c = p.holes[0].xy;
    let whole = i64::from(p.passes.starts) * 1000;
    let mut low = std::collections::BTreeMap::new();
    let mut start = None;
    for m in &path.moves {
        let about = m.arc.is_some_and(|a| (a.center.x - c.x).hypot(a.center.y - c.y) < 1e-9);
        if !about || (m.to.z - m.from.z).abs() <= 1e-9 {
            start = None;
            continue;
        }
        let turn = (m.from.y - c.y).atan2(m.from.x - c.x) / std::f64::consts::TAU;
        // Thousandths of the step between two starts.
        let k = start.get_or_insert((turn * whole as f64).round() as i64).rem_euclid(whole);
        let z = low.entry(k).or_insert(f64::INFINITY);
        *z = f64::min(*z, m.from.z.min(m.to.z) - p.holes[0].floor_z);
    }
    low
}

#[test]
fn every_start_by_itself_reaches_the_exit() {
    for rows in [1, 4] {
        for hand in ThreadHand::ALL {
            for starts in [1, 2, 4, 5, 8] {
                let low = above_exit_per_start(&through(rows, hand, starts, None));
                let want: Vec<i64> = (0..i64::from(starts)).map(|k| k * 1000).collect();
                assert_eq!(low.keys().copied().collect::<Vec<_>>(), want, "{rows} rows, {hand:?}: {starts} starts, evenly turned");
                for (k, at) in &low {
                    assert!(*at < 1e-5, "{rows} rows, {hand:?}, {starts} starts: start {k} begins {at} above the exit");
                }
            }
        }
    }
}

/// The limit from its two sides: 4 starts climb one pitch and keep the run
/// that they had, 5 starts climb more and run as far as they climb.
#[test]
fn one_to_four_starts_keep_one_pitch_and_five_run_a_quarter_lead() {
    for (starts, run) in [(1, 1.5), (2, 1.5), (4, 1.5), (5, 1.875), (8, 3.0)] {
        let p = through(1, ThreadHand::Right, starts, None);
        assert_eq!(p.run_past(), run, "{starts} starts");
        let stated = through(1, ThreadHand::Right, starts, Some(run));
        let (a, b) = (thread_mill(&p).expect("default"), thread_mill(&stated).expect("stated"));
        assert_eq!(a.moves, b.moves, "{starts} starts: the default is the stated {run} mm");
    }
}

#[test]
fn a_stated_break_through_under_the_climb_says_what_is_not_threaded() {
    // 5 starts of 1.5 mm: a 7.5 mm lead, a climb of 1.875 mm.
    let short = through(1, ThreadHand::Right, 5, Some(1.5));
    assert!((above_exit(&short) - 0.375).abs() < 1e-5, "the stated run is kept");
    let note = thread_exit_note(&short, Unit::Millimeters).expect("named");
    for words in ["last 0.375 mm", "7.500 mm lead", "Break-through is 1.500 mm", "at least 1.875 mm", "read at the tool tip"] {
        assert!(note.contains(words), "{words}: {note}");
    }
    let inch = thread_exit_note(&short, Unit::Inches).expect("named");
    assert!(inch.contains("0.01476 in"), "{inch}");
    // One start with no break-through misses a quarter of its pitch.
    let flush = through(1, ThreadHand::Right, 1, Some(0.0));
    assert!((above_exit(&flush) - 0.375).abs() < 1e-5);
    assert!(thread_exit_note(&flush, Unit::Millimeters).is_some_and(|n| n.contains("last 0.375 mm")));
    // From the climb on, nothing is missing.
    assert_eq!(thread_exit_note(&through(1, ThreadHand::Right, 5, Some(1.875)), Unit::Millimeters), None);
    assert!(thread_exit_note(&through(1, ThreadHand::Right, 5, Some(1.874)), Unit::Millimeters).is_some());
}

#[test]
fn a_blind_hole_and_a_boss_have_no_exit_to_name() {
    let mut blind = through(1, ThreadHand::Right, 5, Some(0.0));
    blind.holes[0].through = false;
    assert_eq!(thread_exit_note(&blind, Unit::Millimeters), None);
    let mut boss = through(1, ThreadHand::Right, 5, Some(0.0));
    boss.external = true;
    assert_eq!(thread_exit_note(&boss, Unit::Millimeters), None);
}

#[test]
fn a_stated_bottom_above_a_through_exit_names_the_unthreaded_length() {
    // 1 start of 1.5 mm: climb is 0.375 mm. Bottom at exit (Z0) leaves 0.375 mm bare.
    let mut one = through(1, ThreadHand::Right, 1, None);
    one.holes[0].through = false;
    let note = thread_bottom_exit_note(&one, [0.0], 0.0, Unit::Millimeters).expect("named");
    for words in ["last 0.375 mm", "1.500 mm lead", "climbs 0.375 mm", "stops at Z0.000", "to Z-0.375 or below", "read at the tool tip"] {
        assert!(note.contains(words), "{words}: {note}");
    }
    let inch = thread_bottom_exit_note(&one, [0.0], 0.0, Unit::Inches).expect("named");
    assert!(inch.contains("0.01476 in"), "{inch}");
    // 3 starts of 1.5 mm: climb is 1.125 mm.
    let mut three = through(1, ThreadHand::Right, 3, None);
    three.holes[0].through = false;
    let note = thread_bottom_exit_note(&three, [0.0], 0.0, Unit::Millimeters).expect("named");
    assert!(note.contains("last 1.125 mm") && note.contains("to Z-1.125 or below"), "{note}");
    // Multiple exits at different heights: uses the lowest exit and qualifies the scope.
    let multi = thread_bottom_exit_note(&one, [1.0, -2.0], -2.0, Unit::Millimeters).expect("named");
    assert!(multi.contains("up to the last 0.375 mm of a through hole") && multi.contains("to Z-2.375 or below"), "{multi}");
    // Short Break-through alongside a stated Bottom: clearing Bottom also names Break-through.
    let mut short_bt = through(1, ThreadHand::Right, 1, Some(0.0));
    short_bt.holes[0].through = false;
    let both = thread_bottom_exit_note(&short_bt, [0.0], 0.0, Unit::Millimeters).expect("named");
    assert!(both.contains("clear Bottom and set Break-through to at least 0.375 mm"), "{both}");
    // At or below exit - climb: no note. Just above: named.
    assert_eq!(thread_bottom_exit_note(&one, [0.0], -0.375, Unit::Millimeters), None);
    assert_eq!(thread_bottom_exit_note(&one, [0.0], -1.0, Unit::Millimeters), None);
    assert!(thread_bottom_exit_note(&one, [0.0], -0.374, Unit::Millimeters).is_some());
    // Blind holes (no exits), bosses, and non-finite inputs give no note.
    assert_eq!(thread_bottom_exit_note(&one, [], 0.0, Unit::Millimeters), None);
    let mut boss = one.clone();
    boss.external = true;
    assert_eq!(thread_bottom_exit_note(&boss, [0.0], 0.0, Unit::Millimeters), None);
    assert_eq!(thread_bottom_exit_note(&one, [0.0], f64::NAN, Unit::Millimeters), None);
    assert_eq!(thread_bottom_exit_note(&one, [f64::NAN], 0.0, Unit::Millimeters), None);
}
