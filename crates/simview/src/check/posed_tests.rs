//! Closed-form pins of the posed column (#5120): the frame square to a tool axis, the slab
//! clip of the column to the stock box, and the disc read square to the axis.
//! Provenance: our own values, worked by hand.

use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{Stock, FIELD_BAND};

use super::{basis, clip, Column, Vec3};

const LO: Vec3 = [-40.0, -20.0, -10.0];
const HI: Vec3 = [40.0, 20.0, 0.0];

fn near(a: Vec3, b: Vec3) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-12)
}

/// The tool axis at A (degrees): `Rx(A) z`.
fn at_a(a: f64) -> Vec3 {
    let (s, c) = a.to_radians().sin_cos();
    [0.0, -s, c]
}

#[test]
fn the_frame_of_an_upright_axis_is_x_and_y() {
    assert_eq!(basis([0.0, 0.0, 1.0]), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
}

#[test]
fn the_frame_at_a90_is_x_and_z() {
    assert_eq!(basis([0.0, -1.0, 0.0]), ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
}

#[test]
fn the_frame_is_orthonormal_and_right_handed_for_any_axis() {
    // At A30 the frame is X and (0, cos 30, sin 30).
    let (u, v) = basis(at_a(30.0));
    assert!(near(u, [1.0, 0.0, 0.0]) && near(v, [0.0, 0.75f64.sqrt(), 0.5]), "{u:?} {v:?}");
    for w in [at_a(30.0), at_a(-135.0), [1.0, 0.0, 0.0], [0.6, 0.0, -0.8], [0.0, 0.6, 0.8]] {
        let (u, v) = basis(w);
        let dot = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        assert!((dot(u, u) - 1.0).abs() < 1e-12 && (dot(v, v) - 1.0).abs() < 1e-12, "{w:?}");
        assert!(dot(u, w).abs() < 1e-12 && dot(v, w).abs() < 1e-12 && dot(u, v).abs() < 1e-12, "{w:?}");
        assert!(near(cross, w), "u x v = w for {w:?}: {cross:?}");
    }
}

#[test]
fn the_clip_of_an_upright_column_is_the_z_slab() {
    // Tip at Z-2: the flute (0..20 over the tip) is in the box up to Z0, the holder (20 up) is not.
    assert_eq!(clip(LO, HI, [0.0, 0.0, -2.0], [0.0, 0.0, 1.0], 5.0, (0.0, 20.0)), Some((0.0, 2.0)));
    assert_eq!(clip(LO, HI, [0.0, 0.0, -2.0], [0.0, 0.0, 1.0], 20.0, (20.0, f64::INFINITY)), None);
    // A disc beside the box reaches it only within its radius.
    assert_eq!(clip(LO, HI, [44.0, 0.0, -2.0], [0.0, 0.0, 1.0], 5.0, (0.0, 20.0)), Some((0.0, 2.0)));
    assert_eq!(clip(LO, HI, [46.0, 0.0, -2.0], [0.0, 0.0, 1.0], 5.0, (0.0, 20.0)), None);
}

#[test]
fn the_clip_at_a90_runs_along_minus_y_and_widens_x_and_z() {
    let w = [0.0, -1.0, 0.0];
    // Tip at Y-5: the column runs to the face at Y-20, 15 from the tip.
    assert_eq!(clip(LO, HI, [0.0, -5.0, -5.0], w, 4.0, (0.0, 20.0)), Some((0.0, 15.0)));
    // Tip at Y30, outside the far face: the column enters at t = 10 and leaves at t = 50.
    assert_eq!(clip(LO, HI, [0.0, 30.0, -5.0], w, 4.0, (0.0, f64::INFINITY)), Some((10.0, 50.0)));
    // The disc is square to Y: 3 over the top (Z0) it reaches Z-1, 5 over it does not.
    assert_eq!(clip(LO, HI, [0.0, -5.0, 3.0], w, 4.0, (0.0, 20.0)), Some((0.0, 15.0)));
    assert_eq!(clip(LO, HI, [0.0, -5.0, 5.0], w, 4.0, (0.0, 20.0)), None);
    // The tip past the near face, the column pointing away: nothing.
    assert_eq!(clip(LO, HI, [0.0, -22.0, -5.0], w, 4.0, (0.0, 20.0)), None);
}

#[test]
fn the_clip_of_an_oblique_column_widens_each_slab_by_the_disc_reach() {
    // At A45 from the origin: the column is (0, -t/√2, t/√2), the disc reaches r/√2 in Y and Z.
    let (w, r) = (at_a(45.0), 2.0);
    let (t0, t1) = clip(LO, HI, [0.0, 0.0, 0.0], w, r, (0.0, f64::INFINITY)).unwrap_or((f64::NAN, f64::NAN));
    // Z leaves its slab (Z0 + r/√2) at t = r; Y stays inside it until t = 20√2 + r.
    assert!(t0.abs() < 1e-12 && (t1 - r).abs() < 1e-9, "{t0} {t1}");
    // From Z-30, under the box: Z enters its slab (Z-10 - r/√2) at t = 20√2 - r.
    let (t0, _) = clip(LO, HI, [0.0, 0.0, -30.0], w, r, (0.0, f64::INFINITY)).unwrap_or((f64::NAN, f64::NAN));
    assert!((t0 - (20.0 * 2f64.sqrt() - r)).abs() < 1e-9, "{t0}");
}

#[test]
fn the_disc_of_a_posed_column_is_square_to_the_axis() {
    // A field box Z-10..0; a column along -Y whose axis line runs 1 mm over the top face. A
    // disc of radius 3 square to Y reaches 2 mm into the box; a horizontal one would not.
    let stock = Stock::field_box(Point3::new(-10.0, -10.0, -10.0), Point3::new(10.0, 10.0, 0.0), 0.25, FIELD_BAND).expect("box");
    let (thr, mut reads) = (0.25, 1_000_000usize);
    let col = Column::new([0.0, -1.0, 0.0], [-10.0, -10.0, -10.0, 10.0, 10.0, 0.0]).expect("axis");
    assert_eq!(col.in_material(&stock, Point3::new(0.0, 15.0, 1.0), (0.0, 40.0), 3.0, thr, &mut reads), Ok(true));
    // The same column 4 mm over the top: clear.
    assert_eq!(col.in_material(&stock, Point3::new(0.0, 15.0, 4.0), (0.0, 40.0), 3.0, thr, &mut reads), Ok(false));
    // Pointing away from the box: clear.
    assert_eq!(col.in_material(&stock, Point3::new(0.0, -15.0, -5.0), (0.0, 40.0), 3.0, thr, &mut reads), Ok(false));
    // Into the box: material.
    assert_eq!(col.in_material(&stock, Point3::new(0.0, 15.0, -5.0), (0.0, 40.0), 1.0, thr, &mut reads), Ok(true));
}
