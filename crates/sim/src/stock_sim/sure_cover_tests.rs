//! #9581: tests of [`super`]. Provenance: our own paths; the distance to a path by a search along it.

use super::*;
use crate::cl::{ArcMove, ArcPlane};
use crate::geometry::Point3;

fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(500.0))
}

fn arc(from: f64, to: f64, ccw: bool, z: (f64, f64)) -> Move {
    let at = |a: f64, z: f64| (1.0 + 7.0 * a.cos(), 2.0 + 7.0 * a.sin(), z);
    Move { arc: Some(ArcMove { center: Point2::new(1.0, 2.0), ccw, plane: ArcPlane::Xy }), ..feed(at(from, z.0), at(to, z.1)) }
}

fn flat(moves: &[Move]) -> SimOp<'_> {
    SimOp { moves, radius: 3.0, ball: false, cone: None, corner: None }
}

/// The distance to a line and to an arc of each direction, with its height, against a search along the move.
#[test]
fn the_distance_is_that_of_the_part_that_is_deep_enough() {
    let moves = [feed((-5.0, 0.0, 9.0), (6.0, 4.0, -3.0)), feed((2.0, 2.0, 5.0), (2.0, 2.0, -5.0)), arc(0.3, 2.9, true, (4.0, -4.0)), arc(0.3, 2.9, false, (-4.0, 4.0)), arc(5.5, 5.4, true, (2.0, -6.0))];
    for (i, m) in moves.iter().enumerate() {
        for tip in [-5.5, -2.0, 0.0, 3.0, 20.0] {
            let place = |k: u32| {
                let t = f64::from(k) / 20_000.0;
                let z = m.from.z + (m.to.z - m.from.z) * t;
                let q = match m.arc.and_then(|a| ArcSweep::of(m, a)) {
                    Some(s) => {
                        let a = s.a0 + s.dir * s.span * t;
                        Point2::new(s.ox + s.rad * a.cos(), s.oy + s.rad * a.sin())
                    }
                    None => Point2::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t),
                };
                (z <= tip).then_some(q)
            };
            let deep: Vec<Point2> = (0..=20_000).filter_map(place).collect();
            let Some(track) = track(m, tip) else {
                assert!(deep.is_empty(), "move {i}, tip {tip}");
                continue;
            };
            let way = Way { track, rho: 3.0 };
            for k in 0..60 {
                let q = Point2::new(f64::from(k % 8) * 2.7 - 9.0, f64::from(k / 8) * 2.9 - 9.0);
                let near = deep.iter().map(|d| (d.x - q.x).hypot(d.y - q.y)).fold(f64::INFINITY, f64::min);
                assert!((way.distance(q) - near).abs() < 4e-3, "move {i}, tip {tip}, {q:?}: {} and {near}", way.distance(q));
            }
        }
    }
}

/// A rapid, a tool that leans, a turn of a rotary axis and an arc in a vertical plane cut nothing here.
#[test]
fn a_move_that_this_read_does_not_know_cuts_nothing() {
    let cut = feed((-5.0, 0.0, 0.0), (5.0, 0.0, 0.0));
    let count = |m: Move| SureCuts::of(&[flat(&[m])]).near(Point2::new(0.0, 0.0), 1.0, 1.0, usize::MAX).len();
    assert_eq!(count(cut), 1);
    assert_eq!(count(Move { axis: Some([0.0, 0.0, 1.0]), ..cut }), 1, "an upright tool that is stated");
    assert_eq!(count(Move { kind: MoveKind::Rapid, ..cut }), 0);
    assert_eq!(count(Move { axis: Some([0.0, 0.6, 0.8]), ..cut }), 0);
    assert_eq!(count(Move { rotary: Some(5.0), ..cut }), 0);
    assert_eq!(count(Move { arc: Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xz }), ..cut }), 0);
    assert_eq!(count(feed((f64::NAN, 0.0, 0.0), (5.0, 0.0, 0.0))), 0);
}

/// The area that a line cuts has no hollow side, that of an arc has one: its corners can be cut and its middle not.
#[test]
fn only_a_straight_way_covers_the_hull_of_the_points_that_it_cuts() {
    let cuts = |m: Move, points: &[Point2]| {
        let way = Way { track: track(&m, 1.0).expect("deep"), rho: 3.0 };
        (points.iter().all(|p| way.covers(*p, 0.0)), way.covers_hull(points))
    };
    let turn = arc(0.3, 0.2, true, (0.0, 0.0));
    let across = [Point2::new(8.0, 2.0), Point2::new(-6.0, 2.0), Point2::new(1.0, 9.0)];
    assert_eq!(cuts(turn, &across), (true, false), "the middle of the turn stands");
    let line = feed((-9.0, 2.0, 0.0), (9.0, 2.0, 0.0));
    assert_eq!(cuts(line, &across[..2]), (true, true));
    assert_eq!(cuts(line, &across), (false, false), "one point is out of the cut");
}

/// The index gives each way that all the moves give, and counts the first moves only.
#[test]
fn the_index_reads_as_all_the_moves_do() {
    let at = |k: u32| (f64::from(k) * 0.37, (f64::from(k) * 0.05).sin() * 20.0, (f64::from(k) * 0.11).cos() * 5.0);
    let moves: Vec<Move> = (0..500).map(|k| feed(at(k), at(k + 1))).collect();
    let cuts = SureCuts::of(&[flat(&moves)]);
    for (k, count) in (0..200).flat_map(|k| [(k, 170), (k, usize::MAX)]) {
        let c = Point2::new(f64::from(k), f64::from(k % 41) - 20.0);
        let all = moves.iter().take(count).filter_map(|m| track(m, 1.0)).filter(|t| Way { track: match t { Track::Line(a, b) => Track::Line(*a, *b), Track::Arc { .. } => unreachable!("lines only") }, rho: 3.0 }.meets(c, 2.0)).count();
        assert_eq!(cuts.near(c, 2.0, 1.0, count).len(), all, "{c:?}");
    }
}
