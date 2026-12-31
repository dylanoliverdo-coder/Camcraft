//! The push-out floor's own test (#6600): `ball_center` never returns
//! a radius below the radial drop's touch, and its march reaches a
//! touch that stands farther above the seed than `PUSH_CAP` radii.
//! And the walk's pose-turn split (#7169).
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

#[test]
fn a_flat_face_chord_is_split_until_its_pose_drift_fits_the_guard() {
    // #7169: a flat face beside the axis (an oval's flat side). The
    // stations run parallel to it at `r + tol`, so one chord over the
    // whole run passes the midpoint and the sweep tests - but the
    // radial pose turns about 57 degrees over it, and the swept-ball
    // guard charges the drift of that turn. The walk must split the
    // run until each chord's drift fits half the budget, so that the
    // guard proves the posed path.
    use super::rotary_flow_frame::station_radial;
    use super::rotary_flow_guard::prove_path;
    use super::rotary_flow_guard_sweep::axis_drift;
    use super::rotary_flow_pass::{PassOut, Walk};
    use crate::cl::{Move, MoveKind, Toolpath};
    let ax = Axis {
        origin: Point3::ZERO,
        dir: Point3::new(0.0, 0.0, 1.0),
    };
    let b = basis(&ax).unwrap();
    let (r, tol, face) = (3.175, 0.01, 15.0);
    let q = |y: f64, z: f64| Point3::new(face, y, z);
    let facets = vec![
        Triangle::new(q(-20.0, -5.0), q(20.0, -5.0), q(20.0, 5.0)),
        Triangle::new(q(-20.0, -5.0), q(20.0, 5.0), q(-20.0, 5.0)),
    ];
    let boxes = boxes_of(&facets);
    let at = |x: f64| Ok(Point3::new(face + r + tol, -10.0 + 20.0 * x, 0.0));
    let walk = |frame| {
        let walk = Walk { at: &at, facets: &facets, boxes: &boxes, r, tol, what: "pin", kind: "Rotary Flow" };
        let mut out = PassOut { centers: vec![at(0.0).unwrap()], depth_capped: false };
        walk.flatten_framed(frame, (0.0, at(0.0).unwrap()), (1.0, at(1.0).unwrap()), 0, &mut out).unwrap();
        assert!(!out.depth_capped);
        out.centers
    };
    // The stations posed by their own radials, as the emitter does
    // with no lean; the first move enters under its own pose.
    let posed = |centers: &[Point3]| {
        let to = |c: Point3| {
            let p = station_radial(&ax, &b, c).unwrap();
            let tip = c - Point3::new(r * p[0], r * p[1], r * p[2]);
            Move::new(MoveKind::Feed, tip, tip, Some(100.0)).attach_axis(Some(p))
        };
        let mut moves: Vec<Move> = centers.iter().map(|&c| to(c)).collect();
        for k in 1..moves.len() {
            moves[k].from = moves[k - 1].to;
        }
        Toolpath { moves, ..Toolpath::default() }
    };
    // Without the turn test (no frame) the run is one chord, and the
    // guard refuses it: the pin's fixture is the reporter's failure.
    let one = walk(None);
    assert_eq!(one.len(), 2);
    assert!(prove_path("Rotary Flow", &posed(&one), &facets, &boxes, r, tol).is_err());
    let centers = walk(Some((&ax, &b)));
    assert!(centers.len() > 2, "the run was not split");
    for w in centers.windows(2) {
        let (a, c) = (station_radial(&ax, &b, w[0]).unwrap(), station_radial(&ax, &b, w[1]).unwrap());
        assert!(axis_drift(a, c, r) <= 0.5 * tol + 1e-12, "a chord turns the pose too far");
    }
    prove_path("Rotary Flow", &posed(&centers), &facets, &boxes, r, tol).expect("the split run is proved");
}

#[test]
fn a_flow_pass_over_a_flat_face_keeps_every_chord_turn_in_budget() {
    // #7169, the production wiring: `flow_pass` itself walks a pass
    // between two straight guides on a flat face beside the axis. Its
    // two knots are the guides' ends, so its one span turns the radial
    // about 57 degrees; the pass must split it under its own frame.
    use super::radial_drop::RadialDrop;
    use super::rotary_flow_frame::station_radial;
    use super::rotary_flow_guard_sweep::axis_drift;
    use super::rotary_flow_pass::flow_pass;
    use super::rotary_flow_unwrap::unwrap;
    let ax = Axis {
        origin: Point3::ZERO,
        dir: Point3::new(0.0, 0.0, 1.0),
    };
    let b = basis(&ax).unwrap();
    let (r, tol, face) = (3.175, 0.01, 15.0);
    let q = |y: f64, z: f64| Point3::new(face, y, z);
    let facets = vec![
        Triangle::new(q(-20.0, -5.0), q(20.0, -5.0), q(20.0, 5.0)),
        Triangle::new(q(-20.0, -5.0), q(20.0, 5.0), q(-20.0, 5.0)),
    ];
    let boxes = boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax, r).expect("a valid kernel");
    let g0 = unwrap(&ax, &b, &[q(-10.0, -1.0), q(10.0, -1.0)]);
    let g1 = unwrap(&ax, &b, &[q(-10.0, 1.0), q(10.0, 1.0)]);
    let out = flow_pass(&ax, &b, &facets, &boxes, &g0, &g1, 0.5, r, tol, &drop).expect("the pass plans");
    assert!(!out.depth_capped);
    assert!(out.centers.len() > 2, "the pass was not split");
    for w in out.centers.windows(2) {
        let (a, c) = (station_radial(&ax, &b, w[0]).unwrap(), station_radial(&ax, &b, w[1]).unwrap());
        assert!(axis_drift(a, c, r) <= 0.5 * tol + 1e-12, "a pass chord turns the pose too far");
    }
}
