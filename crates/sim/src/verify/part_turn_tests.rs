//! The other way round of a table, in the frame of the part (#9929), against
//! numbers worked by hand.
//! Provenance: plane rotations of single directions; our own fixtures.

use super::*;
use crate::cl::{ArcMove, ArcPlane, angles_to_axis};
use crate::geo2d::Point2;

const REACH: f64 = 60.0;

fn at(table: f64, head: f64) -> TablePose {
    TablePose { table, head }
}

/// An A table under a B head on the spot: one feed for each table angle.
fn a_table(angles: &[f64]) -> Toolpath {
    let p = Point3::new(1.0, 2.0, 3.0);
    let axis = |a: f64| angles_to_axis([a, 0.0, 0.0]);
    Toolpath::new(angles.iter().map(|a| Move { axis: axis(*a), ..Move::new(MoveKind::Feed, p, p, Some(100.0)) }).collect())
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// A 120 on to A 240 is through A 180: the tool goes straight down, and never up. Each
/// piece holds one axis, and each true axis is within the pad of the piece it is in.
#[test]
fn the_other_way_goes_through_a_180_within_its_pad() {
    let turn = part_turns(&a_table(&[120.0, -120.0]), &[at(120.0, 0.0), at(-120.0, 0.0)], &[at(120.0, 0.0), at(240.0, 0.0)], HeadTilt::B, REACH).expect("read");
    let real: Vec<_> = (0..turn.path.moves.len()).filter(|i| turn.source(*i).is_some()).collect();
    assert!(real.iter().all(|i| turn.source(*i) == Some(1)));
    assert!(turn.pad > 0.0 && turn.pad <= STEP / 2.0 + 1e-9, "{}", turn.pad);
    let n = real.len() as f64;
    for (j, i) in real.iter().enumerate() {
        let axis = turn.path.moves[*i].axis.expect("stated");
        assert_eq!(turn.path.moves[*i - 1].axis, Some(axis), "a piece turns nothing");
        assert!(axis[2] <= -0.5 + 1e-3, "{axis:?} is not on the side of A 180");
        for s in [0.0, 0.5, 1.0] {
            let (sin, cos) = (120.0 + 120.0 * (j as f64 + s) / n).to_radians().sin_cos();
            assert!(apart(axis, [0.0, -sin, cos]) * REACH <= turn.pad + 1e-9, "piece {j}");
        }
    }
}

/// The head tilts with the table: halfway, at A 180 B 30, the tool is at (sin 30, 0, -cos 30).
#[test]
fn the_head_tilts_with_the_table() {
    let p = Point3::new(0.0, 0.0, 0.0);
    let q = Point3::new(10.0, 0.0, 0.0);
    let axis = |pose| Some(axis_in_part(HeadTilt::B, pose));
    let path = Toolpath::new(vec![
        Move { axis: axis(at(120.0, 0.0)), ..Move::new(MoveKind::Rapid, p, p, None) },
        Move { axis: axis(at(-120.0, 60.0)), ..Move::new(MoveKind::Rapid, p, q, None) },
    ]);
    let turn = part_turns(&path, &[at(120.0, 0.0), at(-120.0, 60.0)], &[at(120.0, 0.0), at(240.0, 60.0)], HeadTilt::B, REACH).expect("read");
    let near = turn.path.moves.iter().map(|m| apart(m.axis.expect("stated"), [0.5, 0.0, -0.75f64.sqrt()])).fold(f64::INFINITY, f64::min);
    assert!(near < 0.01, "{near}");
    assert_eq!(turn.path.moves.last().expect("a piece").to, q);
    // The pad has the turn of the head in it: with the head near 0 the two turns are square to each other.
    let real: Vec<_> = (0..turn.path.moves.len()).filter(|i| turn.source(*i).is_some()).collect();
    for (j, i) in real.iter().enumerate() {
        let held = turn.path.moves[*i].axis.expect("stated");
        for s in [0.0, 1.0] {
            let done = (j as f64 + s) / real.len() as f64;
            let ((sa, ca), (sb, cb)) = ((120.0 + 120.0 * done).to_radians().sin_cos(), (60.0 * done).to_radians().sin_cos());
            assert!(apart(held, [sb, -sa * cb, ca * cb]) * REACH <= turn.pad + 1e-9, "piece {j}");
        }
    }
}

/// On an arc the tip stands off its chord. With a tool of no length the pad is that distance alone.
#[test]
fn the_pad_has_the_bulge_of_an_arc() {
    let (p, q) = (Point3::new(50.0, 0.0, 0.0), Point3::new(0.0, 50.0, 0.0));
    let arc = ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy };
    let mut path = a_table(&[120.0, -120.0]);
    (path.moves[0].from, path.moves[0].to) = (p, p);
    (path.moves[1].from, path.moves[1].to, path.moves[1].arc) = (p, q, Some(arc));
    let turn = part_turns(&path, &[at(120.0, 0.0), at(-120.0, 0.0)], &[at(120.0, 0.0), at(240.0, 0.0)], HeadTilt::B, 0.0).expect("read");
    let real: Vec<_> = (0..turn.path.moves.len()).filter(|i| turn.source(*i).is_some()).collect();
    for (j, i) in real.iter().enumerate() {
        let m = &turn.path.moves[*i];
        let truth = arc.point_at(p, q, (j as f64 + 0.5) / real.len() as f64).expect("an arc");
        let off = ((m.from.x + m.to.x) / 2.0 - truth.x).hypot((m.from.y + m.to.y) / 2.0 - truth.y);
        assert!(off > 1e-4 && off <= turn.pad + 1e-9, "piece {j}: {off} past {}", turn.pad);
    }
}

/// Only the move that goes another way is read; one that is the same on both is not.
#[test]
fn a_turn_that_is_the_same_on_both_ways_is_left_out() {
    let poses = [at(120.0, 0.0), at(-120.0, 0.0), at(-110.0, 0.0)];
    let way = [at(120.0, 0.0), at(240.0, 0.0), at(250.0, 0.0)];
    let turn = part_turns(&a_table(&[120.0, -120.0, -110.0]), &poses, &way, HeadTilt::B, REACH).expect("read");
    assert!((0..turn.path.moves.len()).filter_map(|i| turn.source(i)).all(|i| i == 1));
    let same = part_turns(&a_table(&[120.0, -120.0, -110.0]), &poses, &poses, HeadTilt::B, REACH).expect("read");
    assert!(same.path.moves.is_empty());
}

#[test]
fn what_cannot_be_read_is_refused_by_name() {
    let (posted, way) = ([at(120.0, 0.0), at(-120.0, 0.0)], [at(120.0, 0.0), at(240.0, 0.0)]);
    let path = a_table(&[120.0, -120.0]);
    let run = |path: &Toolpath, way: &[TablePose], reach: f64| part_turns(path, &posted, way, HeadTilt::B, reach).map(|_| ()).expect_err("refused");
    assert!(run(&path, &way[..1], REACH).contains("do not belong"));
    assert!(run(&path, &way, f64::NAN).contains("not finite"));
    assert!(run(&path, &[way[0], at(f64::NAN, 0.0)], REACH).contains("not finite"));
    assert!(run(&path, &[way[0], at(300.0, 0.0)], REACH).contains("do not hold its tool axis"));
    let mut c = path;
    c.moves[1].rotary = Some(10.0);
    assert!(run(&c, &way, REACH).contains("turns C"));
}
