//! Unit pins for `bore_ahead::milled_open` (#9907).
//!
//! Provenance: synthetic arc and segment sweeps checking the flat end mill
//! bore-coverage law in `operation::bore_ahead`; no vendor material consulted.

use super::*;
use crate::cl::{ArcMove, ArcPlane, Move};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// Two half arcs of radius `ring` about the origin at `z`.
fn ring(ring: f64, z: f64, ccw: bool) -> Vec<Move> {
    let p = |x: f64| Point3::new(x, 0.0, z);
    let arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw, plane: ArcPlane::Xy });
    let half = |from, to| Move { kind: MoveKind::Feed, from, to, feed: Some(100.0), arc, axis: None, rotary: None };
    vec![half(p(ring), p(-ring)), half(p(-ring), p(ring))]
}

fn open(radius: f64, moves: Vec<Move>, r: f64, drilled: f64) -> bool {
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: r, entry_z: 10.0, floor_z: 0.0, through: true, stepped: false };
    milled_open(&[MillAhead { radius, moves }], &hole, r - BORE_MARGIN, drilled, 0.0)
}

#[test]
fn a_ring_of_a_flat_mill_opens_the_bore_it_swept_and_no_wider_one() {
    for ccw in [true, false] {
        assert!(open(6.35, ring(3.97, 0.0, ccw), 10.13, 0.0), "to 10.32, past the centre");
        assert!(open(6.35, ring(3.78, -1.0, ccw), 10.13, 0.0), "exactly the bore");
        assert!(!open(6.35, ring(3.6, 0.0, ccw), 10.13, 0.0), "to 9.95 only");
        assert!(!open(6.35, ring(3.97, 0.01, ccw), 10.13, 0.0), "stops over the tap's lowest point");
    }
}

#[test]
fn half_a_ring_or_a_core_left_standing_opens_nothing() {
    let mut half = ring(3.97, 0.0, true);
    half.truncate(1);
    assert!(!open(6.35, half, 10.13, 0.0), "one side of the wall stands");
    assert!(!open(2.0, ring(8.3, 0.0, true), 10.13, 0.0), "a core of radius 6.3 stands");
    assert!(!open(2.0, ring(8.3, 0.0, true), 10.13, 6.2), "a sleeve stands round the drilled core");
    assert!(open(2.0, ring(8.3, 0.0, true), 10.13, 6.5), "the drill took the core");
}

#[test]
fn a_rapid_leaned_non_xy_or_non_finite_move_is_no_proof() {
    let with = |f: fn(&mut Move)| {
        let mut m = ring(3.97, 0.0, true);
        m.iter_mut().for_each(f);
        open(6.35, m, 10.13, 0.0)
    };
    assert!(!with(|m| m.kind = MoveKind::Rapid));
    assert!(!with(|m| m.axis = Some([0.0, 0.6, 0.8])));
    assert!(!with(|m| m.rotary = Some(30.0)));
    assert!(!with(|m| {
        if let Some(a) = &mut m.arc {
            a.plane = ArcPlane::Xz;
        }
    }));
    assert!(!with(|m| m.from.z = f64::NAN));
    assert!(!open(6.35, Vec::new(), 10.13, 0.0));
}
