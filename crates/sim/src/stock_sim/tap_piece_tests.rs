//! #10070: which piece of metal a thread answers for, on outlines of M8 x 1.25
//! holes (ISO 724: D1 6.647, D 8) and a 6.8 drill. Our own fixtures.

use super::*;
use crate::geometry::Point3;

#[path = "tap_piece_jobs_tests.rs"]
mod jobs;
#[path = "tap_piece_lean_tests.rs"]
mod lean;

const D1: f64 = 3.3235;
const DRILL: f64 = 3.4;
const TOP: f64 = 15.0;
const TOL: f64 = 0.01;
/// The drill less half of TD1 (6H at 1.25 mm pitch: 0.265), less [`TOL`].
const REACH: f64 = DRILL - 0.1325 - TOL;
const WALL: ThreadWall = ThreadWall { r: D1, fit: 0.02, pitch: 1.25, thread: [0.0, f64::INFINITY], major: 4.0 };
/// The rise of a 118 degree point per mm of radius.
const POINT: f64 = 0.6;
/// A radius of 0 ends one wall: the next one stands alone.
const GAP: (f64, f64) = (0.0, 0.0);
/// A name, the bodies, the foot of the thread, the tip and the point of the
/// drill, and whether the drill is held.
type Row<'a> = (&'a str, &'a [&'a [(f64, f64)]], f64, f64, f64, bool);

/// The `line` of (r, z) pairs from the mouth down, turned about the axis.
fn turned(line: &[(f64, f64)]) -> Vec<Triangle> {
    let p = |(r, z): (f64, f64), k: usize| {
        let t = std::f64::consts::TAU * (k % 96) as f64 / 96.0;
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let walls = line.windows(2).filter(|w| w[0].0 > 0.0 && w[1].0 > 0.0);
    walls.flat_map(|w| (0..96).flat_map(move |k| [Triangle::new(p(w[0], k), p(w[0], k + 1), p(w[1], k + 1)), Triangle::new(p(w[0], k), p(w[1], k + 1), p(w[1], k))])).collect()
}

/// Whether a drill down to `tip`, with the point `cot`, cuts a piece of
/// `bodies` that is not the own piece of a tapped thread down to `low`.
fn held(bodies: &[&[(f64, f64)]], low: f64, tip: f64, cot: f64) -> bool {
    let bodies: Vec<Vec<Triangle>> = bodies.iter().map(|b| turned(b)).collect();
    let bodies: Vec<&[Triangle]> = bodies.iter().map(Vec::as_slice).collect();
    let thread = ThreadWall { thread: [low, f64::INFINITY], ..WALL };
    unthreaded_wall(&bodies, [0.0, 0.0], &[thread], DrillCut { r: DRILL, reach: REACH, tip, cot, tol: TOL })
}

/// The same for one body that the drill goes through.
fn bare(line: &[(f64, f64)], low: f64) -> bool {
    held(&[line], low, -3.0, 0.0)
}

#[test]
fn a_thread_answers_for_its_own_piece_of_metal_only() {
    // The rows of the second review of #10085, each with its number there.
    // The mouth is at z 20.
    let upper = [(D1, 20.0), (D1, 19.0)];
    let lower = [(D1, 18.8), (D1, 14.0)];
    let ear = |r0: f64, r1: f64, s0: f64, s1: f64, foot: f64| [(r0, 20.0), (r1, 19.0), GAP, (s0, 18.8), (s1, foot)];
    let cone = [(D1, 20.0), (D1, 15.0), GAP, (3.80, 11.0), (D1, 6.0)];
    let counterbore = [(6.0, 20.0), (6.0, 15.0), (D1, 15.0), (D1, 4.0)];
    let rows: [Row; 15] = [
        ("1: a drafted ear over a straight one", &[&ear(3.3535, D1, D1, D1, 0.0)], 18.7, -3.0, 0.0, true),
        ("2: a straight ear over a drafted one", &[&ear(D1, D1, D1, 3.2735, 14.0)], 18.6, 10.0, 0.0, true),
        ("3: the same, D1 at its foot", &[&ear(D1, D1, 3.3635, D1, 14.0)], 18.6, 10.0, 0.0, true),
        ("4: an ear at the size of the drill", &[&ear(3.402, 3.402, D1, D1, 0.0)], 18.7, -3.0, 0.0, true),
        ("4: the same in two models", &[&[(3.402, 20.0), (3.402, 19.0)], &[(D1, 18.8), (D1, 0.0)]], 18.7, -3.0, 0.0, true),
        ("5: two ears in two models", &[&upper, &lower], 18.6, 10.0, 0.0, true),
        ("5: two models that touch", &[&upper, &[(D1, 19.0), (D1, 14.0)]], 18.8, 10.0, 0.0, true),
        ("6: the thread goes through the two", &[&upper, &lower], 14.0, 10.0, 0.0, false),
        ("7: the drill stops over the narrow end", &[&cone], 15.0, 8.0, POINT, false),
        ("8: the drill goes through the cone", &[&cone], 15.0, -3.0, POINT, true),
        ("9: a short thread under a counterbore", &[&counterbore], 14.0, 4.0, 0.0, false),
        ("10: a short thread under a countersink", &[&[(6.3235, 20.0), (D1, 17.0), (D1, 4.0)]], 16.0, 4.0, 0.0, false),
        ("11: the thread ends in the chamfer", &[&[(4.0235, 20.0), (D1, 19.3), (D1, 4.0)]], 19.4, 4.0, 0.0, true),
        ("12: a drafted hole, the drill stops over D1", &[&[(3.4435, 20.0), (D1, 1.97)]], 0.47, 6.24, 0.0, false),
        ("a narrow counterbore is an ear that the tap cuts", &[&[(3.7, 20.0), (3.7, 19.0), (D1, 19.0), (D1, 4.0)]], 18.5, 4.0, 0.0, true),
    ];
    for (what, bodies, low, tip, cot, expected) in rows {
        assert_eq!(held(bodies, low, tip, cot), expected, "{what}");
        // The order of the bodies says nothing.
        let turned: Vec<_> = bodies.iter().rev().copied().collect();
        assert_eq!(held(&turned, low, tip, cot), expected, "{what}, the bodies in the other order");
    }
}

#[test]
fn a_drafted_wall_is_a_piece_that_needs_a_thread() {
    // A lower ear from 6 to 1, under an upper one from 15 to 10.
    let ears = |mouth: f64, foot: f64, low: f64| bare(&[(D1, TOP), (D1, 10.0), GAP, (mouth, 6.0), (foot, 1.0)], low);
    for (mouth, foot) in [(D1, D1 - 0.05), (D1, D1 + 0.03), (D1, D1 + 0.07), (D1 + 0.07, D1), (D1 + 0.08, D1 - 0.06)] {
        assert!(ears(mouth, foot, 10.0), "{mouth} to {foot}: no thread");
        assert!(!ears(mouth, foot, 1.0), "{mouth} to {foot}: the thread goes through");
    }
    // Its wall does not go to D1: it is no wall of this thread.
    assert!(ears(D1 + 0.08, D1 + 0.05, 10.0) && ears(D1 + 0.08, D1 + 0.05, 1.0));
    assert!(!ears(DRILL, DRILL, 10.0) && !ears(DRILL + 0.02, DRILL, 10.0), "drawn for the drill");
    // The drill less the band cuts this wall by less than the tolerance.
    let near = REACH + 0.5 * TOL;
    assert!(ears(near, near, 10.0), "a straight lower ear just inside the reduced drill");
    // The rows of one drafted wall are one piece. The thread goes 2 mm into
    // it, and not into the part that is narrower than D1.
    let rows = [(D1, TOP), (D1, 10.0), GAP, (D1, 6.0), (D1 - 0.03, 3.5), (D1 - 0.06, 1.0)];
    assert!(bare(&rows, 4.0) && !bare(&rows, 1.0));
}

#[test]
fn a_wall_that_gets_wider_from_the_thread_needs_none() {
    // A relief in one row and in three rows, under a thread down to 12.
    assert!(!bare(&[(D1, TOP), (D1, 10.0), (D1 + 0.5, 5.0)], 12.0));
    assert!(!bare(&[(D1, TOP), (D1, 10.0), (D1 + 0.03, 9.0), (D1 + 0.06, 8.0), (D1 + 0.4, 6.0)], 12.0));
    // The hole gets narrower there: the drill cuts more than at D1.
    assert!(bare(&[(D1, TOP), (D1, 10.0), (D1 - 0.06, 5.0)], 12.0));
    // A steep room between two ears does not make them one.
    assert!(bare(&[(D1, TOP), (D1, 12.0), (D1 + 0.4, 9.0), (D1, 6.0), (D1, 1.0)], 12.0));
    assert!(bare(&[(D1, TOP), (D1, 12.0), (D1 + 0.4, 9.0), (D1, 6.0), (D1 - 0.05, 1.0)], 12.0));
}

#[test]
fn a_thread_of_less_than_one_pitch_answers_for_its_own_hole_only() {
    let chamfered = [(D1 + 0.7, TOP), (D1, TOP - 0.7), (D1, 5.0)];
    let two = [(D1, TOP), (D1, 10.0), GAP, (D1, 6.0), (D1, 1.0)];
    assert!(!bare(&[(D1, TOP), (D1, 5.0)], TOP - 0.3));
    assert!(!bare(&chamfered, TOP - 1.0), "under a chamfer");
    assert!(bare(&chamfered, TOP - 0.6), "the thread ends in the chamfer");
    assert!(bare(&two, TOP - 0.3), "a second ear");
    assert!(bare(&two, 5.5), "a touch of the second ear");
}

#[test]
fn a_thin_upper_ear_answers_for_its_short_thread_only() {
    // An upper ear of 0.5 mm, a gap of 0.2 mm, and a lower ear. The thread
    // goes 0.1 to 1 mm into the lower ear.
    let ears = |upper: [f64; 2], lower: [f64; 2], low: f64| bare(&[(upper[0], TOP), (upper[1], TOP - 0.5), GAP, (lower[0], TOP - 0.7), (lower[1], 1.0)], low);
    for upper in [[D1, D1], [D1 + 0.03, D1], [D1 + 0.06, D1], [D1 - 0.03, D1]] {
        for lower in [[D1, D1], [D1, D1 - 0.05], [D1 + 0.04, D1]] {
            for low in [TOP - 0.8, TOP - 1.2, TOP - 1.7] {
                assert!(ears(upper, lower, low), "{upper:?} over {lower:?}, the thread to {low}");
            }
            assert!(!ears(upper, lower, 1.0), "{upper:?} over {lower:?}: the thread goes through the two");
        }
    }
    // One hole with a drafted mouth has no wall above it.
    assert!(!bare(&[(D1 + 0.03, TOP), (D1, TOP - 0.5), (D1, 1.0)], TOP - 1.0));
}

#[test]
fn the_point_of_the_drill_can_go_into_the_next_hole() {
    let two: [&[(f64, f64)]; 1] = [&[(D1, TOP), (D1, 9.0), GAP, (D1, 6.0), (D1, 2.0)]];
    assert!(!held(&two, 9.0, 4.5, POINT), "the point does not touch the lower wall");
    assert!(held(&two, 9.0, 4.5, 0.0), "a flat drill cuts it");
}

#[test]
fn each_thread_on_the_axis_answers_for_its_own_piece() {
    let facets = turned(&[(D1, TOP), (D1, 10.0), GAP, (D1, 6.0), (D1, 1.0)]);
    let drill = DrillCut { r: DRILL, reach: REACH, tip: -3.0, cot: 0.0, tol: TOL };
    let ask = |threads: &[ThreadWall]| unthreaded_wall(&[&facets], [0.0, 0.0], threads, drill);
    let (upper, lower) = (ThreadWall { thread: [10.0, TOP], ..WALL }, ThreadWall { thread: [1.0, 6.0], ..WALL });
    assert!(ask(&[upper]) && ask(&[lower]) && !ask(&[upper, lower]));
    // A thread of another size is no thread of this wall.
    assert!(ask(&[upper, ThreadWall { r: D1 + 0.05, ..lower }]));
}
