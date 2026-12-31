//! Unit pins for `carry_side_section` (#9910): helical flat end mill horizontal
//! slices across floor ties, mid-ramp, full-flank interior, and between the two
//! flank tops, for descending and ascending helices.
//! Provenance: analytic linear-Z helix intersection with a horizontal plane.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use super::LevelFlatArc;
use super::super::field_arc::{ArcPiece, arc_sweeps};
use super::super::field_solid::ToolKind;
use super::super::field_sweep::Sweep;
use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

fn helical_quarter(z0: f64, z1: f64, r: f64, flank: f64) -> ArcPiece {
    let rad = 2.0;
    let m = Move::new(MoveKind::Feed, Point3::new(rad, 0.0, z0), Point3::new(0.0, rad, z1), Some(500.0))
        .with_arc(Point2::new(0.0, 0.0), true);
    let arc = m.arc.expect("arc");
    let mut pieces = arc_sweeps(&m, arc, &ToolKind::Flat { r, flank }, 1.0).expect("arc sweeps");
    assert_eq!(pieces.len(), 1, "one quarter-turn piece");
    match pieces.pop().expect("piece") {
        Sweep::Arc(p) => p,
        _ => panic!("expected Sweep::Arc"),
    }
}

#[test]
fn a_helical_slice_bounds_both_floor_and_flank_top_and_refuses_non_finite() {
    // Descending quarter-turn helix: floor runs 10.0 -> 8.0, flank height 3.0
    // (flank tops run 13.0 -> 11.0, full-flank interior is (10.0, 11.0)).
    let desc = helical_quarter(10.0, 8.0, 1.0, 3.0);
    // Below floor and floor ties (including 1-ULP translation rounding) stay empty.
    for z in [7.9, 8.0, 8.0 + 1e-15, 8.0 + 1e-12] {
        assert!(LevelFlatArc::helical_slice(&desc, z).expect("valid").is_none(), "below/tie z={z}");
    }
    // Mid-ramp (z = 9.0): poses with z(tau) < 9.0 are the second half [pi/4, pi/2].
    let mid = LevelFlatArc::helical_slice(&desc, 9.0).expect("valid").expect("mid-ramp slice");
    assert!((mid.sweep.a0 - FRAC_PI_4).abs() < 1e-9 && (mid.sweep.span - FRAC_PI_4).abs() < 1e-9);
    // Full-flank interior (z = 10.5): the entire quarter-turn [0, pi/2] cuts.
    let full = LevelFlatArc::helical_slice(&desc, 10.5).expect("valid").expect("full interior slice");
    assert!(full.sweep.a0.abs() < 1e-12 && (full.sweep.span - FRAC_PI_2).abs() < 1e-12);
    // Between the two flank tops (z = 12.0, in (11.0, 13.0)): only the first half
    // [0, pi/4] still reaches z = 12.0 (pins both flank-top bounds).
    let upper = LevelFlatArc::helical_slice(&desc, 12.0).expect("valid").expect("flank-top band slice");
    assert!(upper.sweep.a0.abs() < 1e-12 && (upper.sweep.span - FRAC_PI_4).abs() < 1e-9);
    // A ray along Y at x = 0.0 passes through the end pose (0, 2) only; at z = 12.0
    // the end pose's flank stops at 11.0, so x = 0.0 must NOT be cut, while x = 2.0 is.
    assert!(upper.xy_chord(Point3::new(0.0, 0.0, 12.0), [0.0, 1.0, 0.0]).is_empty());
    assert!(!upper.xy_chord(Point3::new(2.0, 0.0, 12.0), [0.0, 1.0, 0.0]).is_empty());
    // At and above the highest flank top (13.0): empty.
    for z in [13.0 - 1e-12, 13.0, 13.1] {
        assert!(LevelFlatArc::helical_slice(&desc, z).expect("valid").is_none(), "above flank z={z}");
    }
    // Ascending helix (8.0 -> 10.0, flank 3.0) reverses which half cuts at 9.0 vs 12.0.
    let asc = helical_quarter(8.0, 10.0, 1.0, 3.0);
    let asc_mid = LevelFlatArc::helical_slice(&asc, 9.0).expect("valid").expect("asc mid-ramp");
    assert!(asc_mid.sweep.a0.abs() < 1e-12 && (asc_mid.sweep.span - FRAC_PI_4).abs() < 1e-9);
    let asc_top = LevelFlatArc::helical_slice(&asc, 12.0).expect("valid").expect("asc flank-top band");
    assert!((asc_top.sweep.a0 - FRAC_PI_4).abs() < 1e-9 && (asc_top.sweep.span - FRAC_PI_4).abs() < 1e-9);
    // Non-finite Z returns None so Cut::keep falls through and refuses it by name.
    assert!(LevelFlatArc::helical_slice(&desc, f64::NAN).is_none());
}
