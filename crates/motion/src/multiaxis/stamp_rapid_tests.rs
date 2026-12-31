//! Unit laws of the rapid proof (`stamp_rapid`, #6264).
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::multiaxis::stamp_between::{guard_between, sweep_proved};

const R: f64 = 1.0;
const TOL: f64 = 0.05;
const LYING: [f64; 3] = [0.0, 1.0, 0.0];
/// A short tool: 10 mm from the tip to the holder's top, no part wider
/// than the ball - its reach is 11.
const STACK: Shank = Shank { flute_len: 4.0, shank_r: 1.0, shank_len: 6.0, holder_r: 0.0, holder_len: 0.0 };
const REACH: f64 = 11.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn boxes(f: &[Triangle]) -> Vec<[f64; 6]> {
    f.iter()
        .map(|t| {
            let (a, b, c) = (t.a, t.b, t.c);
            [a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y), a.z.min(b.z).min(c.z),
             a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y), a.z.max(b.z).max(c.z)]
        })
        .collect()
}

/// A closed block x 4..6, y -5..5, z 0..2.5 (12 facets).
fn block() -> Vec<Triangle> {
    let (x0, x1, y0, y1, z0, z1) = (4.0, 6.0, -5.0, 5.0, 0.0, 2.5);
    let v = |i: usize| p(if i & 1 == 0 { x0 } else { x1 }, if i & 2 == 0 { y0 } else { y1 }, if i & 4 == 0 { z0 } else { z1 });
    let quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(v(q[0]), v(q[1]), v(q[2])), Triangle::new(v(q[0]), v(q[2]), v(q[3]))])
        .collect()
}

fn proved(m: Motion) -> Sweep {
    let f = block();
    let b = boxes(&f);
    rapid_proved(m, R, TOL, &STACK, &Mesh::new(&f, &b))
}

/// The rapid of the dogleg case: the lying column runs along +Y through
/// the block's Y span; the tip falls from (0, z 10) to (10, z 0).
fn dogleg() -> Motion {
    Motion { tip0: p(0.0, -20.0, 10.0), a0: LYING, tip1: p(10.0, -20.0, 0.0), a1: LYING }
}

#[test]
fn a_rapid_clear_on_its_straight_line_but_in_on_a_dogleg_is_not_proved() {
    let f = block();
    let b = boxes(&f);
    let mesh = Mesh::new(&f, &b);
    // The straight line passes 1.06 over the block's corner (6, 2.5):
    // the tip-linear sweep proves it.
    let m = dogleg();
    assert_eq!(sweep_proved(m, R, TOL, &f, &b, &mesh.bounds), Sweep::Clear);
    // Z first, then X: the dogleg's corner tip (5, z 0) runs its column
    // through the block.
    let c = p(5.0, -20.0 + R, 0.0);
    let flank_clear = crate::multiaxis::stamp_link::flank_clear;
    assert!(!flank_clear(c, LYING, R, TOL, &f, &b, &mesh.bounds), "the dogleg corner is in the block");
    assert_eq!(rapid_proved(m, R, TOL, &STACK, &mesh), Sweep::Unproved);
}

#[test]
fn a_held_rapid_whose_ball_of_paths_stands_off_the_part_is_clear() {
    // Over the block: the lowest tip of the ball stands at z 15.
    let m = Motion { tip0: p(0.0, -20.0, 20.0), a0: LYING, tip1: p(10.0, -20.0, 20.0), a1: LYING };
    assert_eq!(proved(m), Sweep::Clear);
    // A retract straight off the block's top along its normal: the ball
    // stands on the far side of the top's plane.
    let m = Motion { tip0: p(5.0, -20.0, 2.5 + R), a0: LYING, tip1: p(5.0, -20.0, 12.5), a1: LYING };
    assert_eq!(proved(m), Sweep::Clear);
    // Along the top at contact height on one axis: no dogleg leaves the
    // line, and the column stands the radius off the top.
    let m = Motion { tip0: p(4.0, -20.0, 2.5 + R), a0: LYING, tip1: p(6.0, -20.0, 2.5 + R), a1: LYING };
    assert_eq!(proved(m), Sweep::Clear);
    // The same move 0.1 lower is in by more than the tolerance.
    let m = Motion { tip0: p(4.0, -20.0, 2.4 + R), a0: LYING, tip1: p(6.0, -20.0, 2.4 + R), a1: LYING };
    assert_eq!(proved(m), Sweep::Unproved);
}

#[test]
fn a_facet_wholly_inside_the_swept_columns_is_caught() {
    // The box of tips spans x 0..10, z 10..20; the columns run along +Y
    // through y 0, where a small facet stands 5 from every face.
    let f = [Triangle::new(p(5.0, 0.0, 15.0), p(5.1, 0.0, 15.0), p(5.0, 0.1, 15.0))];
    let b = boxes(&f);
    let m = Motion { tip0: p(0.0, -20.0, 10.0), a0: LYING, tip1: p(10.0, -20.0, 20.0), a1: LYING };
    assert_eq!(rapid_proved(m, R, TOL, &STACK, &Mesh::new(&f, &b)), Sweep::Unproved);
    // Moved out of the columns' reach, it is clear.
    let f = [Triangle::new(p(5.0, 0.0, 25.0), p(5.1, 0.0, 25.0), p(5.0, 0.1, 25.0))];
    let b = boxes(&f);
    assert_eq!(rapid_proved(m, R, TOL, &STACK, &Mesh::new(&f, &b)), Sweep::Clear);
}

/// The tool axis of an A-outer head chain (A about X carries B about Y)
/// at joints `a`, `b` (degrees).
fn head_axis(a: f64, b: f64) -> [f64; 3] {
    let (a, b) = (a.to_radians(), b.to_radians());
    [b.sin(), -a.sin() * b.cos(), a.cos() * b.cos()]
}

#[test]
fn a_turn_between_two_up_poses_whose_joints_swing_the_axis_down_is_not_proved() {
    // The review's case (PR #6282): joints A170 B110 -> A10 B10, both
    // poses up; the tip held at (0, 0, 2) over a plane facet at z 0.
    let (a0, a1) = (head_axis(170.0, 110.0), head_axis(10.0, 10.0));
    assert!(a0[2] > 0.3 && a1[2] > 0.9, "both poses point up: {a0:?} {a1:?}");
    // At 0.35 of the monotone joint move (A114 B75) the axis points down,
    // and the flute's centreline meets the facet 19 mm from the tip.
    let mid = head_axis(114.0, 75.0);
    for (got, want) in mid.iter().zip([0.965926, -0.236443, -0.105271]) {
        assert!((got - want).abs() < 1e-6, "{mid:?}");
    }
    let s = 2.0 / -mid[2];
    assert!((s - 18.998550).abs() < 1e-5 && (mid[0] * s - 18.351190).abs() < 1e-5, "{s}");
    let f = [Triangle::new(p(-100.0, -100.0, 0.0), p(100.0, -100.0, 0.0), p(0.0, 100.0, 0.0))];
    let b = boxes(&f);
    let long = Shank { flute_len: 20.0, shank_r: 1.0, shank_len: 10.0, holder_r: 0.0, holder_len: 0.0 };
    let m = Motion { tip0: p(0.0, 0.0, 2.0), a0, tip1: p(0.0, 0.0, 2.0), a1 };
    assert_ne!(rapid_proved(m, R, TOL, &long, &Mesh::new(&f, &b)), Sweep::Clear);
    // The end poses alone say nothing: the same turn with the short tool
    // is not proved at the same tip either.
    assert_ne!(rapid_proved(m, R, TOL, &STACK, &Mesh::new(&f, &b)), Sweep::Clear);
}

#[test]
fn a_pose_turn_is_proved_only_beyond_the_tools_reach() {
    let back = [0.0, -1.0, 0.0];
    let down = [0.0, 0.0, -1.0];
    // The block's top is z 2.5: a turn whose tips stand the reach (less
    // the tolerance) over it is proved, whatever its poses - a pose
    // pointing straight down included.
    let top = 2.5 + REACH;
    for (a0, a1) in [(LYING, back), (LYING, down), (down, back)] {
        let high = Motion { tip0: p(0.0, -20.0, top), a0, tip1: p(5.0, 0.0, top + 3.0), a1 };
        assert_eq!(proved(high), Sweep::Clear, "{a0:?} -> {a1:?}");
        // A millimetre lower, the tool can reach the block.
        let low = Motion { tip0: p(0.0, -20.0, top - 1.0), ..high };
        assert_eq!(proved(low), Sweep::Unproved, "{a0:?} -> {a1:?}");
    }
    // Beside the part, beyond its reach (y 5 + 12), is clear too; within
    // it (y 5 + 10), at the part's own height, is not.
    let beside = Motion { tip0: p(5.0, 17.0, 1.0), a0: LYING, tip1: p(5.0, 17.0, 1.0), a1: back };
    assert_eq!(proved(beside), Sweep::Clear);
    assert_eq!(proved(Motion { tip0: p(5.0, 15.0, 1.0), tip1: p(5.0, 15.0, 1.0), ..beside }), Sweep::Unproved);
    // A tool with no length stated proves no turn.
    let f = block();
    let b = boxes(&f);
    let none = Shank { flute_len: 0.0, shank_r: 0.0, shank_len: 0.0, holder_r: 0.0, holder_len: 0.0 };
    let far = Motion { tip0: p(0.0, 0.0, 500.0), a0: LYING, tip1: p(0.0, 0.0, 500.0), a1: back };
    assert_eq!(rapid_proved(far, R, TOL, &none, &Mesh::new(&f, &b)), Sweep::Unproved);
    let nan = Shank { holder_len: f64::NAN, ..STACK };
    assert_eq!(rapid_proved(far, R, TOL, &nan, &Mesh::new(&f, &b)), Sweep::Unproved);
    assert_eq!(rapid_proved(far, R, TOL, &STACK, &Mesh::new(&f, &b)), Sweep::Clear);
}

#[test]
fn a_turn_not_proved_where_it_stands_is_lifted_over_the_part_by_the_reach() {
    let f = block();
    let back = [0.0, -1.0, 0.0];
    // The turn to [0 -1 0] high over the block (proved where it stands),
    // a held descent beside it, then a swing in place at z 1.
    let mut high = Move::new(MoveKind::Rapid, p(5.0, -8.0, 100.0), p(5.0, -8.0, 100.0), None);
    high.axis = Some(back);
    let hold = Move::new(MoveKind::Rapid, p(5.0, -8.0, 100.0), p(5.0, -8.0, 1.0), None);
    let mut swing = Move::new(MoveKind::Rapid, p(5.0, -8.0, 1.0), p(5.0, -8.0, 1.0), None);
    swing.axis = Some(LYING);
    let path = Toolpath::new(vec![high, hold, swing]);
    let e = guard_between(&path, &f, R, TOL, &STACK).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains("move 2") && e.contains("within the tool's reach"), "{e}");
    let (lifted, n) = lift_turns(&path, &f, R, &STACK);
    assert_eq!(n, 1);
    // Rise under the held pose, turn at the reach over the top, descend.
    let z = 2.5 + REACH + LIFT;
    let m = &lifted.moves;
    assert_eq!(m.len(), 5);
    assert!(m[2].axis == Some(back) &&(m[2].to.z - z).abs() < 1e-12);
    assert!((m[3].from.z - z).abs() < 1e-12 && (m[3].to.z - z).abs() < 1e-12 && m[3].axis == Some(LYING));
    assert!(m[4].axis == Some(LYING) && (m[4].to.z - 1.0).abs() < 1e-12);
    // The held pose [0 -1 0] points away from the block on the rise, and
    // the lying descent at y -8 has its column through the block: the
    // guard proves the lift's rise and turn, and refuses that descent.
    let e = guard_between(&lifted, &f, R, TOL, &STACK).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains("move 4"), "{e}");
    // Beside the block in X (x 12, 6 off it: within the reach), the lying
    // descent clears it: the lifted path is proved whole.
    let shift = |dx: f64| {
        let moved = path.moves.iter().map(|mv| {
            let mut c = *mv;
            (c.from, c.to) = (p(mv.from.x + dx, mv.from.y, mv.from.z), p(mv.to.x + dx, mv.to.y, mv.to.z));
            c
        });
        Toolpath::new(moved.collect())
    };
    assert!(guard_between(&shift(7.0), &f, R, TOL, &STACK).is_err());
    let (lifted, n) = lift_turns(&shift(7.0), &f, R, &STACK);
    assert_eq!((n, lifted.moves.len()), (1, 5));
    assert!(guard_between(&lifted, &f, R, TOL, &STACK).is_ok());
    // Beyond the reach (x 25), the swing is proved where it stands.
    let (lifted, n) = lift_turns(&shift(20.0), &f, R, &STACK);
    assert_eq!((n, lifted.moves.len()), (0, 3));
    assert!(guard_between(&lifted, &f, R, TOL, &STACK).is_ok());
    // A swing about the ball centre (tips at z 1 and 0) keeps its pivot
    // up there: both ends rise by one height.
    let mut pivot = Move::new(MoveKind::Rapid, p(12.0, -8.0, 1.0), p(12.0, -9.0, 0.0), None);
    pivot.axis = Some([0.0, 0.0, 1.0]);
    let (lifted, _) = lift_turns(&Toolpath::new(vec![high, hold, pivot]), &f, R, &STACK);
    let t = &lifted.moves[3];
    let (c0, c1) = (p(t.from.x, t.from.y - R, t.from.z), p(t.to.x, t.to.y, t.to.z + R));
    assert!((c0.x - c1.x).abs() + (c0.y - c1.y).abs() + (c0.z - c1.z).abs() < 1e-12 &&(t.to.z - (2.5 + REACH + LIFT)).abs() < 1e-12, "{t:?}");
    // A tool with no length is never lifted: the guard refuses the turn.
    let none = Shank { flute_len: 0.0, shank_len: 0.0, ..STACK };
    assert_eq!(lift_turns(&path, &f, R, &none).1, 0);
}

#[test]
fn a_bad_input_is_not_proved() {
    for a in [[0.0, 2.0, 0.0], [f64::NAN, 1.0, 0.0]] {
        let m = Motion { a0: a, a1: a, ..dogleg() };
        assert_eq!(proved(m), Sweep::Unproved, "{a:?}");
    }
    let m = Motion { tip1: p(f64::INFINITY, 0.0, 0.0), ..dogleg() };
    assert_eq!(proved(m), Sweep::Unproved);
}

#[test]
fn a_finite_gap_too_large_to_square_is_not_read_as_clear() {
    // A turn 1e155 over the block with a tool that reaches 1.5e155: the
    // gap squares to infinity, and must not read as clear (#6282).
    let f = block();
    let b = boxes(&f);
    let mesh = Mesh::new(&f, &b);
    let long = Shank { flute_len: 1.5e155, ..STACK };
    let back = [0.0, -1.0, 0.0];
    let at = |z: f64| Motion { tip0: p(5.0, 0.0, 2.5 + z), a0: LYING, tip1: p(5.0, 0.0, 2.5 + z), a1: back };
    assert_eq!(rapid_proved(at(1e155), R, TOL, &long, &mesh), Sweep::Unproved);
    // Beyond that reach, the same turn is proved: the gap is still read.
    assert_eq!(rapid_proved(at(2e155), R, TOL, &long, &mesh), Sweep::Clear);
}

#[test]
fn the_guard_refuses_the_dogleg_rapid_by_name() {
    let f = block();
    let mut high = Move::new(MoveKind::Rapid, p(0.0, -20.0, 30.0), p(0.0, -20.0, 10.0), None);
    high.axis = Some(LYING);
    let mut low = Move::new(MoveKind::Rapid, p(0.0, -20.0, 10.0), p(10.0, -20.0, 0.0), None);
    low.axis = Some(LYING);
    // The turn to the lying pose happens high over the block: proved.
    assert!(guard_between(&Toolpath::new(vec![high]), &f, R, TOL, &STACK).is_ok());
    let e = guard_between(&Toolpath::new(vec![high, low]), &f, R, TOL, &STACK).err().map(|e| e.to_string());
    let e = e.unwrap_or_default();
    assert!(e.contains("swarf rapid between its move ends at move 1"), "{e}");
}

#[test]
fn a_piercing_wall_with_large_tol_or_subslack_floor_fails_closed() {
    let wall = [Triangle::new(p(-100.0, 0.0, -100.0), p(100.0, 0.0, -100.0), p(0.0, 0.0, 100.0))];
    let mut setup = Move::new(MoveKind::Rapid, p(0.0, -50.0, 0.0), p(0.0, -50.0, 0.0), None);
    setup.axis = Some(LYING);
    let mut held = Move::new(MoveKind::Rapid, p(0.0, -20.0, 0.0), p(0.0, -20.0, 0.0), None);
    held.axis = Some(LYING);
    let path = Toolpath::new(vec![setup, held]);
    assert!(!rapid_in_air(p(0.0, -20.0, 0.0), LYING, p(0.0, -20.0, 0.0), LYING, &wall, 1.0, 1.0, &STACK));
    assert!(!rapid_in_air(p(0.0, -20.0, 0.0), LYING, p(0.0, -20.0, 0.0), LYING, &wall, 5e-5, 1e-5, &STACK));
    assert!(guard_between(&path, &wall, 1.0, 1.0, &STACK).is_err());
    assert!(guard_between(&path, &wall, 5e-5, 1e-5, &STACK).is_err());
}

#[test]
fn a_partial_nan_facet_fails_closed() {
    let bad = [
        Triangle::new(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(f64::NAN, 0.0, 0.0)),
        Triangle::new(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0)),
    ];
    assert!(!rapid_in_air(p(0.0, 0.0, 100.0), LYING, p(1.0, 0.0, 100.0), LYING, &bad, R, TOL, &STACK));
    let mut mv = Move::new(MoveKind::Rapid, p(0.0, 0.0, 100.0), p(1.0, 0.0, 100.0), None);
    mv.axis = Some(LYING);
    assert!(guard_between(&Toolpath::new(vec![mv]), &bad, R, TOL, &STACK).is_err());
    let bx = facet_boxes(&bad);
    assert!(bx[0].iter().all(|v| v.is_nan()));
    assert!(Mesh::new(&bad, &bx).bounds.iter().all(|v| v.is_nan()));
}
