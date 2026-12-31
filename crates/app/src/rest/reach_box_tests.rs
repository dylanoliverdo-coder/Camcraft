//! #9377: the outer bound of a cut that the columns cannot follow.
//! Provenance: our own geometry, computed by hand.

use super::*;
use crate::cl::{ArcMove, ArcPlane};
use crate::geo2d::Point2;

fn feed(from: [f64; 3], to: [f64; 3], axis: Option<[f64; 3]>) -> Move {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Move { axis, ..Move::new(MoveKind::Feed, p(from), p(to), Some(100.0)) }
}

fn near(got: Option<(Point3, Point3)>, want: ([f64; 3], [f64; 3])) {
    let (lo, hi) = got.expect("a box");
    for (got, want) in [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].into_iter().zip(want.0.into_iter().chain(want.1)) {
        assert!((got - want).abs() < 1e-9, "{lo:?} {hi:?}");
    }
}

/// A tool of radius 5 and 40 long, with 1 mm round it.
#[test]
fn the_box_goes_from_the_tip_along_the_axis() {
    let upright = [feed([0.0; 3], [10.0, 0.0, 0.0], None)];
    near(reach(&upright, 5.0, 40.0), ([-6.0, -6.0, -1.0], [16.0, 6.0, 41.0]));
    let from_the_front = [feed([0.0; 3], [10.0, 0.0, 0.0], Some([0.0, -1.0, 0.0]))];
    near(reach(&from_the_front, 5.0, 40.0), ([-6.0, -41.0, -6.0], [16.0, 1.0, 6.0]));
    let two = [feed([0.0; 3], [10.0, 0.0, 0.0], None), feed([10.0, 0.0, 0.0], [10.0, 0.0, 0.0], Some([0.6, 0.0, 0.8]))];
    near(reach(&two, 5.0, 40.0), ([-46.0; 3], [56.0, 46.0, 46.0]));
}

#[test]
fn an_arc_is_in_the_box_and_a_turned_part_has_none() {
    let mut arc = feed([10.0, 0.0, 0.0], [0.0, 10.0, 0.0], None);
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: false, plane: ArcPlane::Xy });
    let (lo, hi) = reach(&[arc], 0.0, 1.0).expect("a box");
    assert!(lo.x <= -10.0 && lo.y <= -10.0 && hi.x >= 10.0 && hi.y >= 10.0, "{lo:?} {hi:?}");
    let mut turned = feed([0.0; 3], [1.0, 0.0, 0.0], None);
    turned.rotary = Some(90.0);
    assert_eq!(reach(&[turned], 5.0, 40.0), None);
    assert_eq!(reach(&[feed([f64::NAN, 0.0, 0.0], [0.0; 3], None)], 5.0, 40.0), None);
    assert_eq!(reach(&[], 5.0, 40.0), None);
}

/// Each point of the box is under a strip.
#[test]
fn the_strips_go_over_the_whole_box() {
    for (x, y) in [(100.0, 7.0), (7.0, 100.0), (90.0, 61.0), (2000.0, 1500.0)] {
        let (moves, r) = strips(Point3::new(3.0, -5.0, 2.0), Point3::new(3.0 + x, -5.0 + y, 9.0));
        assert!(moves.iter().all(|m| m.from.z == 2.0 && m.to.z == 2.0), "{x} x {y}");
        for i in 0..=40 {
            for j in 0..=40 {
                let p = (3.0 + x * f64::from(i) / 40.0, -5.0 + y * f64::from(j) / 40.0);
                let under = |m: &Move| {
                    let (dx, dy) = (p.0.clamp(m.from.x.min(m.to.x), m.from.x.max(m.to.x)) - p.0, p.1.clamp(m.from.y.min(m.to.y), m.from.y.max(m.to.y)) - p.1);
                    dx.hypot(dy) <= r + 1e-9
                };
                assert!(moves.iter().any(under), "{x} x {y}: {p:?}");
            }
        }
    }
}
