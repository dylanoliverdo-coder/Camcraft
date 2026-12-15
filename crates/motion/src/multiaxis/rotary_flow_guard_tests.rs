//! The plunge pin of the swept-ball guard (#6600). Since the push-out
//! floor no Rotary Flow station stands under an overhang, so no kernel
//! test reaches `prove_path`'s plunge refusal end to end any more. This
//! pin judges a radial plunge through a floating facet directly: the
//! guard must refuse it as a plunge, at its spot under the facet.
//! (`rotary_flow_guard.rs` is past 400 lines, so the pin lives here.)
//!
//! Provenance: our own hand-built facet (the sweep suite's overhang
//! over the first flow station); nothing of vendor binaries.

use super::rotary_flow_guard::prove_path;
use super::rotary_flow_pass::boxes_of;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A radial plunge of a 1 mm ball (pose +X, so the centre stands one
/// radius out from the tip) whose centre runs from radius 16 down to
/// `end`.
fn plunge(end: f64) -> Toolpath {
    let m = Move::new(MoveKind::Plunge, p3(15.0, 0.0, 0.0), p3(end - 1.0, 0.0, 0.0), Some(100.0))
        .with_axis([1.0, 0.0, 0.0]);
    Toolpath {
        moves: vec![m],
        ..Toolpath::default()
    }
}

#[test]
fn a_radial_plunge_through_an_overhang_is_refused_as_a_plunge() {
    // The facet floats at radius 13.5 over the station at radius 11.
    let facets = vec![Triangle::new(
        p3(13.5, -0.5, -0.5),
        p3(13.5, 0.5, -0.5),
        p3(13.5, 0.0, 0.5),
    )];
    let boxes = boxes_of(&facets);
    // Control: the same plunge stopped 1.5 mm short of the facet is
    // proved - the refusal below is the facet's, not the move's.
    prove_path("Rotary Flow", &plunge(15.0), &facets, &boxes, 1.0, 0.01)
        .expect("a plunge clear of the facet is proved");
    let e = prove_path("Rotary Flow", &plunge(11.0), &facets, &boxes, 1.0, 0.01)
        .expect_err("a plunge through the overhang is refused");
    let msg = e.to_string();
    assert!(msg.contains("(a plunge)") && msg.contains("sweeps the ball"), "{msg}");
    let at = e.location().expect("the refusal names its spot");
    assert!(
        at.x < 13.5 && at.y.abs() < 0.5 && at.z.abs() < 0.5,
        "the refusal stands at {at:?}, not under the overhang"
    );
}
