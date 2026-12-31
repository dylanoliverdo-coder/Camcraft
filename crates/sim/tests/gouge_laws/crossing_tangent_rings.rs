//! #7309: the crossing law (a) on two rings that touch from inside, the
//! R4 and R2 circles of a 2D Chamfer that meet at X4 Y0. The joint rule
//! of #7035 reads the recorded pair as a touch. This module shows that the
//! pair is one (the true arcs overlap by less than a nanometre), and that
//! an inner ring that really breaks through the outer one by two reaches
//! or more always warns, wherever the chord joints fall.
//!
//! Gate map (#7309): covers camcraft_sim::verify (crossing).
//!
//! Provenance: plane circle geometry (the gap of two circles is the centre
//! distance against the radii); our own synthetic circles.

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all};

const Z: f64 = 9.5;
/// The gouge tolerance the pairs are read at (the operation layer's).
const TOL: f64 = 0.01;

type P = (f64, f64);

/// The rides that the 2D Chamfer planned for the two circles, as posted
/// (on the 1e-6 mm grid): the arc ends of each ring and its arc centre.
const OUTER: ([P; 3], P) = ([(0.094713, -3.998879), (-3.530472, 1.880364), (3.371208, 2.152896)], (-1e-6, 0.0));
const INNER: ([P; 3], P) = ([(2.111346, -1.996898), (0.214962, 0.90202), (3.673691, 1.094878)], (2.0, 0.0));

/// A clockwise ring of three arcs, moved by `dx` along X.
fn ring((ends, c): ([P; 3], P), dx: f64) -> Vec<Move> {
    let at = |p: P| Point3::new(p.0 + dx, p.1, Z);
    (0..3)
        .map(|k| Move::new(MoveKind::Feed, at(ends[k]), at(ends[(k + 1) % 3]), Some(1200.0)).with_arc(Point2::new(c.0 + dx, c.1), false))
        .collect()
}

/// The outer ring, a rapid, then the inner ring moved by `dx`: moves 0-2
/// and 4-6.
fn rings(outer: ([P; 3], P), inner: ([P; 3], P), dx: f64) -> Toolpath {
    let mut moves = ring(outer, 0.0);
    let up = Point3::new(0.0, 0.0, 20.0);
    moves.push(Move::new(MoveKind::Rapid, up, up, None));
    moves.extend(ring(inner, dx));
    Toolpath { moves, ..Toolpath::default() }
}

/// A circle's three arc ends, the first at the angle `phase`.
fn circle(c: P, r: f64, phase: f64) -> ([P; 3], P) {
    let end = |k: f64| {
        let a = phase - k * std::f64::consts::TAU / 3.0;
        (c.0 + r * a.cos(), c.1 + r * a.sin())
    };
    ([end(0.0), end(1.0), end(2.0)], c)
}

/// Both readings of the verifier's law agree and give these pairs.
fn pairs(t: &Toolpath) -> Vec<[usize; 2]> {
    let all = verify_crossed_pairs_all(t, TOL);
    assert_eq!(verify_crossed_pairs(t, TOL), all, "bucketed == all-pairs");
    all
}

#[test]
fn the_recorded_chamfer_rings_touch_and_do_not_warn() {
    // How far the inner ring stands out of the outer one: the centre
    // distance plus the inner radius, less the outer radius. Each arc end
    // is read, so the grid rounding of every one is in the answer.
    let radii = |(ends, c): ([P; 3], P)| ends.map(|p| (p.0 - c.0).hypot(p.1 - c.1));
    let centres = (INNER.1.0 - OUTER.1.0).hypot(INNER.1.1 - OUTER.1.1);
    let widest = radii(INNER).into_iter().fold(f64::MIN, f64::max);
    let narrowest = radii(OUTER).into_iter().fold(f64::MAX, f64::min);
    let overlap = centres + widest - narrowest;
    assert!(overlap.abs() < 2e-6, "the rings touch to the posting grid: overlap {overlap:e} mm");

    let t = rings(OUTER, INNER, 0.0);
    // The exact law reads the chords of the touch as a crossing.
    assert_eq!(crossed_pairs_all(&t, TOL), vec![[2, 6]], "the fixture is on its knife edge");
    assert_eq!(pairs(&t), Vec::<[usize; 2]>::new());
}

#[test]
fn the_recorded_rings_warn_when_the_inner_one_breaks_through() {
    for over in [0.002, 0.003, 0.005, 0.01, 0.05, 0.5] {
        let got = pairs(&rings(OUTER, INNER, over));
        assert!(!got.is_empty(), "an overlap of {over} mm was hidden");
    }
}

#[test]
fn no_joint_phase_hides_a_ring_two_reaches_through_the_other() {
    // The phases turn the chord joints of each ring past the touch point,
    // so joints within one reach of each other occur at many offsets.
    // A ring that breaks through crosses the other one twice, and one
    // reported pair holds the post: this pins the outcome for the ring
    // pair. The rule at one joint is pinned in `crossing_joint`.
    for over in [0.002, 0.003, 0.005] {
        for i in 0..24 {
            for j in 0..24 {
                let (a, b) = (0.2 + f64::from(i) * 0.0677, 0.2 + f64::from(j) * 0.0783);
                let t = rings(circle((0.0, 0.0), 4.0, a), circle((2.0, 0.0), 2.0, b), over);
                assert!(!pairs(&t).is_empty(), "overlap {over} mm, phases {a} and {b}: hidden");
            }
        }
    }
}
