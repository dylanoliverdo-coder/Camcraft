//! The machine path of a turning table under a tilting head (#9778),
//! against numbers worked by hand.
//! Provenance: plane rotations of single points; our own fixtures.

use super::*;
use crate::cl::{MoveKind, angles_to_axis};

const PIVOT: Point3 = Point3 { x: 0.0, y: 0.0, z: 0.0 };

fn posed(from: [f64; 3], to: [f64; 3], letters: [f64; 3]) -> Move {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Move { axis: angles_to_axis(letters), ..Move::new(MoveKind::Feed, p(from), p(to), Some(100.0)) }
}

fn near(p: Point3, q: [f64; 3]) {
    assert!((p.x - q[0]).hypot(p.y - q[1]).hypot(p.z - q[2]) < 1e-6, "{p:?} is not {q:?}");
}

/// The posted line of the issue: `X33 Y-2.281 Z1.317 A-60` at B180. The
/// table puts the tip at X-33 Z-1.317, and the tool leans by A alone.
#[test]
fn a_b_table_at_180_carries_the_tip_to_the_other_side() {
    let path = Toolpath::new(vec![posed([30.0, -2.281, 1.317], [33.0, -2.281, 1.317], [-60.0, 180.0, 0.0])]);
    let m = machine_path(&path, &[TablePose { table: 180.0, head: -60.0 }], HeadTilt::A, PIVOT).expect("read");
    assert_eq!(m.source, [0]);
    near(m.path.moves[0].from, [-30.0, -2.281, -1.317]);
    near(m.path.moves[0].to, [-33.0, -2.281, -1.317]);
    let a = m.path.moves[0].axis.expect("posed");
    near(Point3::new(a[0], a[1], a[2]), [0.0, 60f64.to_radians().sin(), 0.5]);
}

/// B +90 turns the tool toward +X against the part, so the table turns a
/// point at +X up to +Z. A +90 on an A table turns a point at +Y down to -Z.
#[test]
fn the_table_turns_the_part_against_the_letter() {
    let b = Toolpath::new(vec![posed([10.0, 0.0, 0.0], [10.0, 5.0, 0.0], [0.0, 90.0, 0.0])]);
    let m = machine_path(&b, &[TablePose { table: 90.0, head: 0.0 }], HeadTilt::A, PIVOT).expect("read");
    near(m.path.moves[0].to, [0.0, 5.0, 10.0]);
    let a = Toolpath::new(vec![posed([0.0, 10.0, 0.0], [5.0, 10.0, 0.0], [90.0, 0.0, 0.0])]);
    let m = machine_path(&a, &[TablePose { table: 90.0, head: 0.0 }], HeadTilt::B, PIVOT).expect("read");
    near(m.path.moves[0].to, [5.0, 0.0, -10.0]);
}

/// A half turn inside one move is cut so that each true point stands
/// within the pad of its chord, and the pieces join.
#[test]
fn a_turn_inside_a_move_stays_within_its_pad() {
    let up = posed([40.0, 0.0, 20.0], [40.0, 0.0, 20.0], [0.0, 0.0, 0.0]);
    let path = Toolpath::new(vec![up, posed([40.0, 0.0, 20.0], [60.0, 3.0, 20.0], [0.0, 180.0, 0.0])]);
    let poses = [TablePose { table: 0.0, head: 0.0 }, TablePose { table: 180.0, head: 0.0 }];
    let m = machine_path(&path, &poses, HeadTilt::A, PIVOT).expect("read");
    assert!(m.pad > 0.0 && m.pad <= TURN_CHORD + 1e-12, "{}", m.pad);
    let turned = &m.path.moves[1..];
    let n = turned.len() as f64;
    assert!(n > 10.0);
    for (j, mv) in turned.iter().enumerate() {
        if j > 0 {
            assert_eq!(mv.from, turned[j - 1].to);
        }
        let s = (j as f64 + 0.5) / n;
        let (x, t) = (40.0 + 20.0 * s, std::f64::consts::PI * s);
        // R(-t) about Y of (x, 3s, 20).
        let truth = [x * t.cos() - 20.0 * t.sin(), 3.0 * s, x * t.sin() + 20.0 * t.cos()];
        let mid = [(mv.from.x + mv.to.x) / 2.0, (mv.from.y + mv.to.y) / 2.0, (mv.from.z + mv.to.z) / 2.0];
        let off = (truth[0] - mid[0]).hypot(truth[1] - mid[1]).hypot(truth[2] - mid[2]);
        assert!(off <= m.pad + 1e-9, "piece {j}: {off} past the pad {}", m.pad);
    }
}

/// The head letter runs with the table inside one move: each piece leans at its own fraction.
#[test]
fn the_head_leans_with_the_table_inside_a_move() {
    let at = [40.0, 0.0, 20.0];
    let path = Toolpath::new(vec![posed(at, at, [0.0; 3]), posed(at, at, [60.0, 90.0, 0.0])]);
    let poses = [TablePose { table: 0.0, head: 0.0 }, TablePose { table: 90.0, head: 60.0 }];
    let m = machine_path(&path, &poses, HeadTilt::A, PIVOT).expect("read");
    let turned = &m.path.moves[1..];
    assert!(turned.len() > 4);
    for (j, mv) in turned.iter().enumerate() {
        let (s, c) = (60.0 * (j as f64 + 1.0) / turned.len() as f64).to_radians().sin_cos();
        let a = mv.axis.expect("posed");
        near(Point3::new(a[0], a[1], a[2]), [0.0, -s, c]);
    }
}

/// A 90 is one axis for each B. With the table at zero the head goes there with no B, whatever B the path
/// says, and the laws read that B from the letters of the axis. The move stays one move.
#[test]
fn a_move_with_the_table_at_zero_has_the_axis_of_the_head() {
    let at = [40.0, 0.0, 20.0];
    let zero = |head| TablePose { table: 0.0, head };
    for a in [90.0, -90.0] {
        let path = Toolpath::new(vec![posed(at, at, [0.0; 3]), posed(at, at, [a, 70.0, 0.0])]);
        let m = machine_path(&path, &[zero(0.0), zero(a)], HeadTilt::A, PIVOT).expect("read");
        assert_eq!((m.source.as_slice(), m.pad), (&[0, 1][..], 0.0));
        let letters = crate::cl::axis_to_angles(m.path.moves[1].axis.expect("posed"));
        assert!((letters[0] - a).abs() < 1e-6 && letters[1].abs() < 1e-6, "A{a}: {letters:?}");
    }
    // A move that states no axis still states none.
    let plain = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Some(100.0));
    let m = machine_path(&Toolpath::new(vec![plain]), &[zero(0.0)], HeadTilt::A, PIVOT).expect("read");
    assert_eq!(m.path.moves[0].axis, None);
}

#[test]
fn what_cannot_be_read_is_refused_by_name() {
    let good = posed([0.0; 3], [1.0, 0.0, 0.0], [-60.0, 180.0, 0.0]);
    let pose = TablePose { table: 180.0, head: -60.0 };
    let run = |m: Move, p: &[TablePose]| machine_path(&Toolpath::new(vec![m]), p, HeadTilt::A, PIVOT).map(|_| ()).expect_err("refused");
    assert!(run(good, &[]).contains("do not belong"));
    assert!(run(good, &[TablePose { head: 60.0, ..pose }]).contains("do not hold its tool axis"));
    assert!(run(good, &[TablePose { table: f64::NAN, ..pose }]).contains("not finite"));
    assert!(run(Move { rotary: Some(10.0), ..good }, &[pose]).contains("turns C"));
}

/// The table angles of the other ways of `angles`.
fn ways(angles: &[f64]) -> Vec<Vec<f64>> {
    let poses: Vec<_> = angles.iter().map(|&table| TablePose { table, head: 30.0 }).collect();
    let angles = |way: Vec<TablePose>| way.into_iter().map(|p| {
        assert_eq!(p.head, 30.0);
        p.table
    }).collect();
    other_ways(&poses).into_iter().map(angles).collect()
}

/// #9841: worked by hand. Each way ends on the same pose, off by whole turns, and the
/// moves after it go on from there.
#[test]
fn a_turn_of_a_half_turn_or_more_has_another_way() {
    assert_eq!(ways(&[120.0, -120.0, -110.0]), [[120.0, 240.0, 250.0]], "240 deg back is 120 deg on");
    assert_eq!(ways(&[-120.0, 120.0]), [[-120.0, -240.0]]);
    assert_eq!(ways(&[0.0, 180.0]), [[0.0, -180.0]], "a half turn has no short way");
    assert_eq!(ways(&[0.0, -180.0]), [[0.0, 180.0]]);
    // A whole turn can stand still or go round either way.
    assert_eq!(ways(&[0.0, 360.0]), [[0.0, 0.0], [0.0, -360.0]]);
    assert_eq!(ways(&[0.0, -360.0]), [[0.0, 0.0], [0.0, 360.0]]);
    assert_eq!(ways(&[-300.0, 300.0]), [[-300.0, -420.0], [-300.0, -60.0]], "600 deg on is 120 back or 240 on");
}

#[test]
fn a_turn_under_a_half_turn_has_one_way() {
    assert_eq!(ways(&[10.0, 189.9, 20.0, -120.0]), Vec::<Vec<f64>>::new());
    assert_eq!(ways(&[]), Vec::<Vec<f64>>::new());
}
