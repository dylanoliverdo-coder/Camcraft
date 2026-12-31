//! The chord count law of `arc_chords` for a circle whose endpoint radii
//! differ only by float noise, and the spiral bound of a real radius
//! ramp (#2520).

use super::*;
use crate::geo2d::Point2;

const R: f64 = 5.0;
const TOL: f64 = 0.01;
const K: usize = 7;

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn ccw_xy(center: Point2) -> ArcMove {
    ArcMove { center, ccw: true, plane: ArcPlane::Xy }
}

/// The sagitta step of a circle of radius `r`: r(1 - cos(step/2)) = tol.
fn sagitta_step(r: f64) -> f64 {
    2.0 * (1.0 - TOL / r).acos()
}

/// A sweep just under `K` sagitta steps. The circle law gives `K`
/// chords. The spiral bound `sqrt(8 tol / r)` is smaller than the
/// sagitta step by about a relative tol / (12 r), so it gives `K + 1`.
fn sweep() -> f64 {
    sagitta_step(R) * K as f64 * (1.0 - 5e-5)
}

fn dist_to_segment(q: Point2, a: Point2, b: Point2) -> f64 {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    let len2 = ux * ux + uy * uy;
    let t = if len2 > 0.0 { (((q.x - a.x) * ux + (q.y - a.y) * uy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * ux).hypot(q.y - a.y - t * uy)
}

/// The largest distance from the sampled curve (radius linear in the
/// sweep, as `arc_chords` reads it) to its own chord.
fn worst_chord_error(cs: &[(Point2, Point2)], ra: f64, rb: f64, d: f64) -> f64 {
    let n = cs.len() as f64;
    let mut worst: f64 = 0.0;
    for (j, (a, b)) in cs.iter().enumerate() {
        for k in 0..=64 {
            let t = (j as f64 + k as f64 / 64.0) / n;
            let (th, r) = (d * t, ra + (rb - ra) * t);
            worst = worst.max(dist_to_segment(pt(r * th.cos(), r * th.sin()), *a, *b));
        }
    }
    worst
}

#[test]
fn a_circle_with_noise_radii_gets_the_sagitta_chord_count() {
    let d = sweep();
    let a = pt(R, 0.0);
    let on = pt(R * d.cos(), R * d.sin());
    // Move the end point by float steps until its radius reads as
    // different from `R`: the noise of a computed endpoint.
    let b = (1..64u64)
        .map(|i| pt(f64::from_bits(on.x.to_bits() + i), on.y))
        .find(|b| b.x.hypot(b.y) != R);
    let Some(b) = b else {
        panic!("no float step changes the end radius");
    };
    let rb = b.x.hypot(b.y);
    assert!(rb != R && (rb - R).abs() < 1e-14, "noise only: rb = {rb}");
    let cs = arc_chords(a, b, ccw_xy(pt(0.0, 0.0)), TOL);
    assert_eq!(cs.len(), K, "the noise must not add a chord to a circle");
    // The exact circle gives the same count.
    let exact = arc_chords(a, on, ccw_xy(pt(0.0, 0.0)), TOL);
    assert_eq!(exact.len(), K);
    let worst = worst_chord_error(&cs, R, rb, d);
    assert!(worst <= TOL, "chord error {worst} over tol {TOL}");
}

#[test]
fn a_lattice_step_of_radius_change_keeps_the_spiral_bound() {
    // A micron is not float noise: the spiral bound still applies.
    let d = sweep();
    let rb = R + 1e-6;
    let cs = arc_chords(pt(R, 0.0), pt(rb * d.cos(), rb * d.sin()), ccw_xy(pt(0.0, 0.0)), TOL);
    assert_eq!(cs.len(), K + 1);
    let worst = worst_chord_error(&cs, R, rb, d);
    assert!(worst <= TOL, "chord error {worst} over tol {TOL}");
}

#[test]
fn a_real_spiral_stays_inside_the_tolerance() {
    let d = sweep();
    for rb in [5.5, 2.0, 20.0] {
        let cs = arc_chords(pt(R, 0.0), pt(rb * d.cos(), rb * d.sin()), ccw_xy(pt(0.0, 0.0)), TOL);
        let r = R.max(rb);
        let bound = (8.0 * TOL / r.hypot(2.0 * (rb - R).abs() / d)).sqrt();
        assert!(cs.len() as f64 >= d / bound - 1e-6, "rb {rb}: {} chords", cs.len());
        let worst = worst_chord_error(&cs, R, rb, d);
        assert!(worst <= TOL, "rb {rb}: chord error {worst} over tol {TOL}");
    }
}
