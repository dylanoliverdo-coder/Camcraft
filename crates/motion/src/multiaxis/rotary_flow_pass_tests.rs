//! The push-out floor's own test (#6600): `ball_center` never returns
//! a radius below the radial drop's touch, and its march reaches a
//! touch that stands farther above the seed than `PUSH_CAP` radii.
//!
//! Provenance: our own hand-built facet; nothing of vendor binaries.

use super::axis::Axis;
use super::rotary_flow_pass::{ball_center, boxes_of};
use super::rotary_flow_unwrap::basis;
use crate::geometry::{Point3, Triangle};

#[test]
fn a_seed_far_below_the_touch_marches_out_to_it() {
    // One facet on the plane x = 20 over the station's radial. The
    // seed at radius 5 stands 15 mm from it - the unsigned distance
    // clears it, as it cleared a centre buried in a twisted lobe. The
    // touch of a 1 mm ball is radius 21, 16 radii above the seed:
    // past the old corridor (`seed + PUSH_CAP * r` = 10) and past the
    // old fixed step count. The station must stand on the touch.
    let ax = Axis {
        origin: Point3::ZERO,
        dir: Point3::new(0.0, 0.0, 1.0),
    };
    let b = basis(&ax).unwrap();
    let facets = vec![Triangle::new(
        Point3::new(20.0, -1.0, 0.0),
        Point3::new(20.0, 1.0, 0.0),
        Point3::new(20.0, 0.0, 1.0),
    )];
    let boxes = boxes_of(&facets);
    let th = -std::f64::consts::FRAC_PI_2;
    let c = ball_center(&ax, &b, &facets, &boxes, th, 0.3, 5.0, 1.0, 0.01, Some(21.0)).unwrap();
    assert!(c.x >= 21.0 - 1e-9 && c.x < 21.1, "the station stands at {c:?}, not on the touch");
    // No touch: the seed in the air stays where it is.
    let c = ball_center(&ax, &b, &facets, &boxes, th, 0.3, 5.0, 1.0, 0.01, None).unwrap();
    assert!((c.x - 5.0).abs() < 1e-9, "{c:?}");
}
