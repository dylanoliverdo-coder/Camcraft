//! #5643: the 5-Axis Contour rides the outside of the model only. A band
//! that meets an inside wall open from above (a through window) is
//! refused by name; a hole whose columns all cross the solid (a pocket
//! open from below, the buried wavefront's kin) is dropped silently as
//! before; and the 3-axis waterline over the window does not change.
//! A long buried hole with one short open mouth is refused too: the
//! open-column test reads every point of the hole loop, not a sample.
//!
//! Provenance: our own made-up blocks; no vendor material.

use super::{R, TOL, control, finish, p3};
use camcraft_motion::finishing3d::waterline;
use camcraft_motion::geometry::Triangle;
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::contour5d;

type Rect = (f64, f64, f64, f64);

const BLOCK: Rect = (0.0, 0.0, 40.0, 30.0);
const WIN: Rect = (12.0, 9.0, 28.0, 21.0);

fn quad(f: &mut Vec<Triangle>, a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) {
    let q = |v: [f64; 3]| p3(v[0], v[1], v[2]);
    f.push(Triangle::new(q(a), q(b), q(c)));
    f.push(Triangle::new(q(a), q(c), q(d)));
}

/// Vertical walls around `r` from `z0` to `z1`, facing out (`out`) or in.
fn walls(f: &mut Vec<Triangle>, r: Rect, z0: f64, z1: f64, out: bool) {
    let mut v = [(r.0, r.1), (r.2, r.1), (r.2, r.3), (r.0, r.3)];
    if !out {
        v.reverse();
    }
    for k in 0..4 {
        let (a, b) = (v[k], v[(k + 1) % 4]);
        quad(f, [a.0, a.1, z0], [b.0, b.1, z0], [b.0, b.1, z1], [a.0, a.1, z1]);
    }
}

/// A horizontal face over `r`, facing up or down.
fn cap(f: &mut Vec<Triangle>, r: Rect, z: f64, up: bool) {
    let (a, b, c, d) = ([r.0, r.1, z], [r.2, r.1, z], [r.2, r.3, z], [r.0, r.3, z]);
    if up { quad(f, a, b, c, d) } else { quad(f, a, d, c, b) }
}

/// A horizontal face over `o` less the hole `i`, as four rectangles.
fn frame(f: &mut Vec<Triangle>, o: Rect, i: Rect, z: f64, up: bool) {
    for r in [(o.0, o.1, o.2, i.1), (o.0, i.3, o.2, o.3), (o.0, i.1, i.0, i.3), (i.2, i.1, o.2, i.3)] {
        cap(f, r, z, up);
    }
}

/// The 40 x 30 x 16 block with a vertical through window.
fn window_block() -> Vec<Triangle> {
    let mut f = Vec::new();
    walls(&mut f, BLOCK, 0.0, 16.0, true);
    walls(&mut f, WIN, 0.0, 16.0, false);
    frame(&mut f, BLOCK, WIN, 16.0, true);
    frame(&mut f, BLOCK, WIN, 0.0, false);
    f
}

/// The same block with the window closed at Z 10: a pocket open from
/// below, whose ring columns all cross the roof.
fn pocket_from_below() -> Vec<Triangle> {
    let mut f = Vec::new();
    walls(&mut f, BLOCK, 0.0, 16.0, true);
    walls(&mut f, WIN, 0.0, 10.0, false);
    cap(&mut f, WIN, 10.0, false);
    cap(&mut f, BLOCK, 16.0, true);
    frame(&mut f, BLOCK, WIN, 0.0, false);
    f
}

/// Round cavity of the mouth fixture: centre, radius, polygon sides.
const CAV: (f64, f64, f64, usize) = (20.0, 15.0, 11.0, 256);
/// The cavity's roof, high over the band (no level's ball reaches it).
const ROOF: f64 = 14.5;

/// A round cavity open from below whose roof is solid except one square
/// shaft to the top face: the mouth. The shaft is centred on the hole
/// loop at angle `at` and only 0.06 mm wider than the column, so the
/// open column stands over one or two of the loop's many points only.
/// Measured at the band's levels (Z 6, 5.225, 5): the hole loop has 768
/// points and only points 538 and 539 stand clear, which the old
/// 1-in-3 sample (`len / 256`) skipped at every level.
fn cavity_with_mouth(at: f64) -> Vec<Triangle> {
    let (cx, cy, rad, n) = CAV;
    let ring = rad - R;
    let (ox, oy) = (cx + ring * at.cos(), cy + ring * at.sin());
    let h = R - TOL + 0.06;
    let shaft = (ox - h, oy - h, ox + h, oy + h);
    let sq = (cx - rad, cy - rad, cx + rad, cy + rad);
    let mut f = Vec::new();
    walls(&mut f, BLOCK, 0.0, 16.0, true);
    let v = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        (cx + rad * a.cos(), cy + rad * a.sin())
    };
    for k in 0..n {
        let (a, b) = (v(k + 1), v(k));
        quad(&mut f, [a.0, a.1, 0.0], [b.0, b.1, 0.0], [b.0, b.1, ROOF], [a.0, a.1, ROOF]);
    }
    frame(&mut f, sq, shaft, ROOF, false);
    walls(&mut f, shaft, ROOF, 16.0, false);
    frame(&mut f, BLOCK, shaft, 16.0, true);
    frame(&mut f, BLOCK, sq, 0.0, false);
    f
}

#[test]
fn contour5d_refuses_a_long_buried_hole_with_a_short_open_mouth() {
    let e = contour5d(&cavity_with_mouth(0.3), &finish(6.0, 5.0), &control(15.0, 0.0, Some(60.0)), None).err();
    match e {
        Some(GenError::Invalid(why)) => {
            assert!(why.contains("5-Axis Contour") && why.contains("inside wall"), "{why}");
        }
        other => panic!("#5643: the open mouth of a long hole loop must be refused by name, got {other:?}"),
    }
}

#[test]
fn contour5d_refuses_a_band_in_a_through_window_by_name() {
    let e = contour5d(&window_block(), &finish(14.0, 4.0), &control(15.0, 0.0, Some(60.0)), None).err();
    match e {
        Some(GenError::Invalid(why)) => {
            assert!(why.contains("5-Axis Contour") && why.contains("inside wall"), "{why}");
        }
        other => panic!("#5643: a band in a through window must be refused by name, got {other:?}"),
    }
}

#[test]
fn contour5d_keeps_a_hole_whose_columns_cross_the_solid() {
    let got = contour5d(&pocket_from_below(), &finish(8.0, 3.0), &control(15.0, 0.0, Some(60.0)), None)
        .expect("a pocket open from below is no inside wall the ladder could reach");
    assert!(!got.moves.is_empty());
}

#[test]
fn the_three_axis_waterline_over_the_window_is_unchanged() {
    let got = waterline(&window_block(), &finish(14.0, 4.0)).expect("the 3-axis waterline still rides the outside");
    assert!(!got.moves.is_empty());
}
