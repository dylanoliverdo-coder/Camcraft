//! Unit laws of the swept flank proof (`stamp_between`, #6232).
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;
use crate::cl::Move;
use crate::geo2d::Point2;
use crate::multiaxis::stamp_link::flank_clear;
use super::super::avoid::Shank;

/// The tool stack a rapid of the guard is proved for (#6264).
const STACK: Shank = Shank { flute_len: 4.0, shank_r: 1.0, shank_len: 6.0, holder_r: 0.0, holder_len: 0.0 };

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn boxed(f: &[Triangle]) -> (Vec<[f64; 6]>, [f64; 6]) {
    let boxes: Vec<[f64; 6]> = f
        .iter()
        .map(|t| {
            let (a, b, c) = (t.a, t.b, t.c);
            [a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y), a.z.min(b.z).min(c.z),
             a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y), a.z.max(b.z).max(c.z)]
        })
        .collect();
    let mut bounds = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for b in &boxes {
        for i in 0..3 {
            bounds[i] = bounds[i].min(b[i]);
            bounds[i + 3] = bounds[i + 3].max(b[i + 3]);
        }
    }
    (boxes, bounds)
}

const R: f64 = 3.0;
const TOL: f64 = 0.05;

fn sweep(m: Motion, f: &[Triangle]) -> Sweep {
    let (boxes, bounds) = boxed(f);
    sweep_proved(m, R, TOL, f, &boxes, &bounds)
}

fn ends_clear(m: Motion, f: &[Triangle]) -> bool {
    let (boxes, bounds) = boxed(f);
    let c0 = add(m.tip0, m.a0, R);
    let c1 = add(m.tip1, m.a1, R);
    flank_clear(c0, m.a0, R, TOL, f, &boxes, &bounds) && flank_clear(c1, m.a1, R, TOL, f, &boxes, &bounds)
}

/// A spike whose tip stands at `(0, y, 5)`, pointing toward +Y from
/// far behind it, so only the middle of a move along X meets it.
fn spike(y: f64) -> Triangle {
    Triangle::new(p(0.0, y, 5.0), p(-0.2, y - 6.0, 5.0), p(0.2, y - 6.0, 5.0))
}

#[test]
fn a_spike_between_two_clear_ends_of_a_level_move_is_in() {
    // An upright column at y 0 runs from x -6 to x 6; the spike tip
    // stands 2.9 off its line at x 0, and each end stands 6 away.
    let up = [0.0, 0.0, 1.0];
    let m = Motion { tip0: p(-6.0, 0.0, 0.0), a0: up, tip1: p(6.0, 0.0, 0.0), a1: up };
    let f = [spike(-2.9)];
    assert!(ends_clear(m, &f), "both ends are proved clear");
    match sweep(m, &f) {
        Sweep::In { depth, t } => {
            assert!((depth - 0.05).abs() < 1e-3, "depth past the tolerance {depth}");
            assert!((t - 0.5).abs() < 0.05, "the middle of the move, got t {t}");
        }
        other => panic!("the spike between the ends is in the sweep, got {other:?}"),
    }
    // A spike 3.0 off the line holds the floor everywhere.
    assert_eq!(sweep(m, &[spike(-3.0)]), Sweep::Clear);
}

#[test]
fn a_turn_whose_middle_pose_leans_into_a_wall_is_in() {
    // The tip stands still; the axis turns 60 deg about Y, from 30 deg
    // off +Z toward -X to 30 deg toward +X. A plate at z 9.5 stands over
    // the upright column only: the end columns pass beside its edges
    // (x = +-2.5) and are clear, the upright middle meets it.
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let m = Motion { tip0: p(0.0, 0.0, 0.0), a0: [-s, 0.0, c], tip1: p(0.0, 0.0, 0.0), a1: [s, 0.0, c] };
    let plate = [
        Triangle::new(p(-0.5, -5.0, 9.5), p(0.5, -5.0, 9.5), p(0.5, 5.0, 9.5)),
        Triangle::new(p(-0.5, -5.0, 9.5), p(0.5, 5.0, 9.5), p(-0.5, 5.0, 9.5)),
    ];
    assert!(ends_clear(m, &plate), "both end columns pass beside the plate");
    assert!(matches!(sweep(m, &plate), Sweep::In { .. }), "{:?}", sweep(m, &plate));
}

#[test]
fn a_move_far_from_the_part_is_clear_and_cheap() {
    let up = [0.0, 0.0, 1.0];
    let lean = [0.6, 0.0, 0.8];
    let m = Motion { tip0: p(-6.0, 40.0, 0.0), a0: up, tip1: p(6.0, 40.0, 0.0), a1: lean };
    assert_eq!(sweep(m, &[spike(-2.9)]), Sweep::Clear);
}

#[test]
fn a_bad_axis_or_a_half_turn_is_not_proved() {
    let f = [spike(-2.9)];
    let up = [0.0, 0.0, 1.0];
    for a in [[0.0, 0.0, 2.0], [f64::NAN, 0.0, 1.0], [0.0, 0.0, -1.0]] {
        let m = Motion { tip0: p(0.0, 40.0, 0.0), a0: up, tip1: p(1.0, 40.0, 0.0), a1: a };
        assert_eq!(sweep(m, &f), Sweep::Unproved, "{a:?}");
    }
}

#[test]
fn the_cell_error_covers_the_slerps_bulge_off_its_chord() {
    // A cell of no extent along the column (twist 0) at lever 10 mm: the
    // tip stands still and the axis turns 0.4 rad. The true column point
    // leaves the cell's chord by the sagitta 10 (1 - cos 0.2) = 0.1993
    // mm at the middle. The cell's error must cover that - the slerp
    // term alone does here - and not by more than a few percent.
    let (lever, th) = (10.0, 0.4f64);
    let (s, c) = ((th * 0.5).sin(), (th * 0.5).cos());
    let (a0, a1, o) = ([-s, 0.0, c], [s, 0.0, c], p(0.0, 0.0, 0.0));
    let mut off = 0.0f64;
    for k in 0..=100 {
        let t = k as f64 / 100.0;
        let chord = add(add(o, a0, lever * (1.0 - t)), a1, lever * t);
        off = off.max(dist(add(o, slerp(a0, a1, th, t), lever), chord));
    }
    assert!((off - lever * (1.0 - c)).abs() < 1e-9, "the sagitta, got {off}");
    let e = cell_error(lever, th, 0.0);
    assert!(e >= off, "the cell error {e} does not cover the slerp's bulge {off}");
    assert!(e <= off * 1.02, "the cell error {e} is slack over the bulge {off}");
    // The twist term is added to it, never traded for it.
    assert!((cell_error(lever, th, 0.8) - e - 0.2).abs() < 1e-12);
}

/// A feed lands at the origin leaning 20 deg toward -Y; the next feed is
/// the CW half circle about (12, 0) to (24, 0), stated upright, so the
/// pose turns back while the tip rides the arc through (12, 12).
fn leaned_then(arc: bool) -> Toolpath {
    let (s, c) = (20f64.to_radians().sin(), 20f64.to_radians().cos());
    let land = Move::new(MoveKind::Feed, p(-5.0, 0.0, 0.0), p(0.0, 0.0, 0.0), Some(800.0)).with_axis([0.0, -s, c]);
    let mut round = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(24.0, 0.0, 0.0), Some(800.0)).with_axis(UP);
    if arc {
        round = round.with_arc(Point2::new(12.0, 0.0), false);
    }
    Toolpath::new(vec![land, round])
}

#[test]
fn a_leaned_arc_cannot_use_its_clear_straight_chord_as_a_proof() {
    // A shelf at z 5 stands over the arc's middle, 9 mm and more off the
    // straight chord from (0, 0) to (24, 0): the chord's sweep is clear
    // of it, the arc's column (10 deg off upright at (12, 12)) pierces it.
    let shelf = [Triangle::new(p(9.0, 9.0, 5.0), p(15.0, 9.0, 5.0), p(12.0, 15.0, 5.0))];
    assert!(guard_between(&leaned_then(false), &shelf, R, TOL, &STACK).is_ok(), "the straight chord is clear of the shelf");
    match guard_between(&leaned_then(true), &shelf, R, TOL, &STACK) {
        Err(GenError::Invalid(m)) => assert!(m.contains("between its move ends at move 1") && m.contains("arc"), "{m}"),
        other => panic!("a leaned arc is not proved by its chord, got {other:?}"),
    }
    // An arc the pose never leans on is the base plan's own: no claim here.
    let upright = Toolpath::new(leaned_then(true).moves[1..].to_vec());
    assert!(guard_between(&upright, &shelf, R, TOL, &STACK).is_ok());
}
