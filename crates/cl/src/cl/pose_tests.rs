//! #6918: the face-to-letters inverse. `tilt_letters` of an axis, read
//! back through `angles_to_axis` (and the frame the generators build from
//! the same letters), gives that axis; the three faces of the issue's
//! table read their A and B; the letters stay in the bounds `Tilt`
//! accepts; and an axis with no direction gives no letters.
//! Provenance: our own pose law (`cl::pose`), checked with plain
//! trigonometry; no vendor material.

use super::{angles_to_axis, tilt_letters};
use crate::cl::TiltedFrame;
use crate::geometry::Point3;

const TIGHT: f64 = 1e-12;

fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= tol)
}

/// The issue's table: the upper slope, the left slope and the underside.
/// The upper slope's normal is the table's own 4-place rounding of the
/// face at A -18.1158 (sin and cos of 18.1158 deg), so it is pinned twice:
/// exact from the true normal, and within that rounding from the table.
#[test]
fn the_table_faces_read_their_a_and_b() {
    let up = 18.1158_f64.to_radians();
    let [a, b] = tilt_letters([0.0, up.sin(), up.cos()]).expect("upper slope");
    assert!((a + 18.1158).abs() < 1e-9 && b == 0.0, "upper slope: A {a} B {b}");
    let [a, b] = tilt_letters([0.0, 0.3109, 0.9504]).expect("upper slope, table");
    assert!((a + 18.1158).abs() < 3e-3 && b == 0.0, "upper slope from the rounded normal: A {a} B {b}");
    // The left slope rises 5 over 3: the table's (0, -0.8575, 0.5145).
    let [a, b] = tilt_letters([0.0, -5.0, 3.0]).expect("left slope");
    assert!((a - 59.0362).abs() < 1e-4 && b == 0.0, "left slope: A {a} B {b}");
    let [a, b] = tilt_letters([0.0, -0.8575, 0.5145]).expect("left slope, table");
    assert!((a - 59.0362).abs() < 3e-3 && b == 0.0, "left slope from the rounded normal: A {a} B {b}");
    // The face opposite the top: A 0, B 180 - never -180, never -0.
    let [a, b] = tilt_letters([0.0, 0.0, -1.0]).expect("underside");
    assert_eq!((a.to_bits(), b), (0.0_f64.to_bits(), 180.0), "underside: A {a} B {b}");
    let [a, b] = tilt_letters([-0.0, 0.0, -1.0]).expect("underside, negative zero X");
    assert_eq!((a.to_bits(), b), (0.0_f64.to_bits(), 180.0), "underside: A {a} B {b}");
    // The top is no tilt at all, bit for bit.
    let [a, b] = tilt_letters([0.0, 0.0, 1.0]).expect("top");
    assert_eq!((a.to_bits(), b.to_bits()), (0.0_f64.to_bits(), 0.0_f64.to_bits()));
}

/// A face that needs A and B together: both letters move, and they
/// rebuild the face's normal.
#[test]
fn a_face_with_an_x_lean_needs_a_and_b_together() {
    let n = unit([-0.3, 0.4, 0.8]);
    let [a, b] = tilt_letters(n).expect("letters");
    assert!(a.abs() > 1.0 && b.abs() > 1.0, "both letters move: A {a} B {b}");
    assert!((a - (-n[1]).asin().to_degrees()).abs() < TIGHT, "A {a}");
    assert!((b - n[0].atan2(n[2]).to_degrees()).abs() < TIGHT, "B {b}");
    let back = angles_to_axis([a, b, 0.0]).expect("axis");
    assert!(close(back, n, TIGHT), "{back:?} vs {n:?}");
}

/// Round trip over the sphere: letters inside the bounds, and the axis
/// that `angles_to_axis` and the generators' frame rebuild from them is
/// the asked one.
#[test]
fn every_direction_round_trips_through_the_letters_and_the_frame() {
    let mut seen = 0;
    for i in 0..=24 {
        for j in 0..48 {
            let pol = f64::from(i) * std::f64::consts::PI / 24.0;
            let az = f64::from(j) * std::f64::consts::PI / 24.0;
            let n = [pol.sin() * az.cos(), pol.sin() * az.sin(), pol.cos()];
            let [a, b] = tilt_letters(n).unwrap_or_else(|| panic!("no letters for {n:?}"));
            assert!((-90.0..=90.0).contains(&a) && (-180.0..=180.0).contains(&b) && b != -180.0, "{n:?}: A {a} B {b}");
            let back = angles_to_axis([a, b, 0.0]).expect("axis");
            assert!(close(back, unit(n), 1e-9), "{n:?} -> A {a} B {b} -> {back:?}");
            let f = TiltedFrame::from_angles(Point3::new(1.0, 2.0, 3.0), a, b).expect("frame");
            assert!(close(f.axis, unit(n), 1e-9), "the frame stands along {:?}, not {n:?}", f.axis);
            seen += 1;
        }
    }
    assert_eq!(seen, 25 * 48);
}

/// An axis along +-Y (A +-90) holds B 0, whatever dust X and Z carry.
#[test]
fn a_horizontal_axis_along_y_holds_b_zero() {
    assert_eq!(tilt_letters([1e-15, -1.0, -1e-15]), Some([90.0, 0.0]));
    assert_eq!(tilt_letters([0.0, 1.0, 0.0]), Some([-90.0, 0.0]));
}

/// No direction, no letters: never a guessed tilt.
#[test]
fn an_axis_with_no_direction_gives_no_letters() {
    assert_eq!(tilt_letters([0.0, 0.0, 0.0]), None);
    assert_eq!(tilt_letters([f64::NAN, 0.0, 1.0]), None);
    assert_eq!(tilt_letters([0.0, f64::INFINITY, 1.0]), None);
}
