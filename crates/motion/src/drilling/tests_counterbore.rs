//! Provenance: original fixtures from elementary plate geometry, for #6535.
//!
//! The fold keeps only the narrow wall of a counterbored hole;
//! `recognize_counterbores` reads the wide ring it drops, with its side.

use super::tests::{circle, circle_cw, ring_walls};
use super::{recognize, recognize_counterbores};
use crate::geometry::Triangle;

const N: usize = 32;

/// A plate Z0..10 with one hole: `(radius, z_low, z_high)` walls.
fn plate_with(walls: &[(f64, f64, f64)]) -> Vec<Triangle> {
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), 0.0, 10.0);
    for &(r, z0, z1) in walls {
        m.extend(ring_walls(&circle_cw(0.0, 0.0, r, N), z0, z1));
    }
    m
}

#[test]
fn a_ring_at_the_mouth_is_read_with_its_diameter_and_depth() {
    let m = plate_with(&[(2.5, 0.0, 6.0), (4.5, 6.0, 10.0)]);
    let rings = recognize_counterbores(&m);
    assert_eq!(rings.len(), 1, "{rings:?}");
    let c = rings[0];
    assert!((c.radius - 4.5).abs() < 1e-6 && (c.hole_radius - 2.5).abs() < 1e-6, "{c:?}");
    assert_eq!((c.floor_z, c.entry_z), (6.0, 10.0), "{c:?}");
    assert!(c.at_mouth, "{c:?}");
    // The hole list is unchanged: one stepped hole, the narrow wall.
    let h = recognize(&m);
    assert_eq!(h.len(), 1, "{h:?}");
    assert!(h[0].stepped && (h[0].radius - 2.5).abs() < 1e-6, "{h:?}");
}

#[test]
fn a_ring_at_the_far_end_is_not_at_the_mouth() {
    let m = plate_with(&[(2.5, 4.0, 10.0), (4.5, 0.0, 4.0)]);
    let rings = recognize_counterbores(&m);
    assert_eq!(rings.len(), 1, "{rings:?}");
    assert_eq!((rings[0].floor_z, rings[0].entry_z), (0.0, 4.0), "{rings:?}");
    assert!(!rings[0].at_mouth, "{rings:?}");
}

#[test]
fn a_plain_hole_and_an_empty_mesh_have_no_ring() {
    assert!(recognize_counterbores(&plate_with(&[(2.5, 0.0, 10.0)])).is_empty());
    assert!(recognize_counterbores(&[]).is_empty());
}
