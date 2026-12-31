//! #7026: a seeded property over corner angles, cutter radii and every
//! seam: the cut walk of a ring never comes inside the cutter radius of
//! the model - convex outside corners, concave pocket corners, and the
//! inner fillet of an L-shaped part, each ring walked both ways.
//! Provenance: analytic fixtures - convex polygons on a circle and an L,
//! their corners cut into chords whose vertices lie on the true circle (as
//! an offset tessellates them).

use std::f64::consts::PI;

use super::*;
use crate::machining2d::arcs::fit_arcs_sided;

/// The fit tolerance of a fine contour.
const TOL: f64 = 0.01;
/// How far a feed may come inside the cutter radius: rounding only.
const SINK: f64 = 1e-5;
/// A climb outside ring walks clockwise: the air is left of travel.
const AIR_LEFT: Option<bool> = Some(true);

/// A seeded generator (64-bit LCG, Knuth's MMIX constants): the same cases
/// on every host.
struct Lcg(u64);

impl Lcg {
    /// A number in `[0, 1)`.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A convex model, clockwise, with `k` vertices on a circle of radius 20
/// and every exterior turn at least 30 degrees (sharp corners down to an
/// inside angle of 15 degrees).
fn model(rng: &mut Lcg, k: usize) -> Vec<Point2> {
    let min = PI / 6.0;
    let w: Vec<f64> = (0..k).map(|_| rng.next() + 0.05).collect();
    let sum: f64 = w.iter().sum();
    let spare = 2.0 * PI - min * k as f64;
    let mut a = rng.next() * 2.0 * PI;
    let mut out = Vec::with_capacity(k);
    for wi in w {
        out.push(Point2::new(20.0 * a.cos(), 20.0 * a.sin()));
        a -= min + spare * wi / sum;
    }
    out
}

/// The cutter-centre ring of `m` at radius `r`, clockwise, without its
/// closing vertex: each corner is chords on the true circle, no chord
/// deeper than `sag`.
fn grown(m: &[Point2], r: f64, sag: f64) -> Vec<Point2> {
    let k = m.len();
    let step = 2.0 * (1.0 - sag / r).acos();
    let normal = |a: Point2, b: Point2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        dx.atan2(-dy)
    };
    let mut out = Vec::new();
    for i in 0..k {
        let (prev, here, next) = (m[(i + k - 1) % k], m[i], m[(i + 1) % k]);
        let a_in = normal(prev, here);
        let turn = (a_in - normal(here, next)).rem_euclid(2.0 * PI);
        let chords = ((turn / step).ceil() as usize).max(2);
        out.extend((0..=chords).map(|c| {
            let a = a_in - turn * c as f64 / chords as f64;
            Point2::new(here.x + r * a.cos(), here.y + r * a.sin())
        }));
    }
    out
}

/// Distance from `p` to the segment `a`-`b`.
fn to_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

/// Distance from `p` (outside it) to the convex model `m`.
fn to_model(p: Point2, m: &[Point2]) -> f64 {
    (0..m.len()).map(|i| to_seg(p, m[i], m[(i + 1) % m.len()])).fold(f64::INFINITY, f64::min)
}

/// Points along `walk` from `start`: each line and arc sampled, its
/// midpoint included; an arc's radius goes from its start's to its end's.
fn samples(start: Point2, walk: &[Seg]) -> Vec<Point2> {
    const N: usize = 32;
    let mut out = vec![start];
    let mut cur = start;
    for seg in walk {
        match seg {
            Seg::Line(v) => {
                for &q in v {
                    out.extend((1..=N).map(|s| {
                        let t = s as f64 / N as f64;
                        Point2::new(cur.x + (q.x - cur.x) * t, cur.y + (q.y - cur.y) * t)
                    }));
                    cur = q;
                }
            }
            Seg::Arc { center, ccw, to } => {
                let (r0, r1) = (dist(cur, *center), dist(*to, *center));
                let a0 = (cur.y - center.y).atan2(cur.x - center.x);
                let sw = sweep(cur, *to, *center, *ccw);
                let sign = if *ccw { 1.0 } else { -1.0 };
                out.extend((1..=N).map(|s| {
                    let t = s as f64 / N as f64;
                    let (a, r) = (a0 + sign * sw * t, r0 + (r1 - r0) * t);
                    Point2::new(center.x + r * a.cos(), center.y + r * a.sin())
                }));
                cur = *to;
            }
        }
    }
    out
}

#[test]
fn no_seam_brings_the_cutter_inside_its_radius_at_any_corner() {
    let mut rng = Lcg(7026);
    let mut wrapped = 0;
    for case in 0..24 {
        let k = 3 + case % 4;
        let m = model(&mut rng, k);
        let r = 0.5 + 9.5 * rng.next();
        let sag = 0.001 + 0.008 * rng.next();
        let pts = grown(&m, r, sag);
        let n = pts.len();
        for s in 0..n {
            let poly: Vec<Point2> = (0..=n).map(|i| pts[(s + i) % n]).collect();
            let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
            let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
            if walk != fit {
                wrapped += 1;
            }
            for (i, q) in samples(poly[0], &walk).into_iter().enumerate() {
                let d = to_model(q, &m);
                assert!(
                    d >= r - SINK,
                    "case {case} (k {k}, r {r:.4}, sag {sag:.4}), seam {s}, sample {i} at ({:.4}, {:.4}): {:.6} mm inside",
                    q.x,
                    q.y,
                    r - d
                );
            }
        }
    }
    assert!(wrapped > 0, "no seam was wrapped: the property read nothing");
}

/// Each sample of the cut walk of `pts` from every seam, walked with the
/// air on `air_left`; `check` reads each sample. Returns how many seams
/// the wrap changed.
fn every_seam(pts: &[Point2], air_left: Option<bool>, mut check: impl FnMut(usize, Point2)) -> usize {
    let n = pts.len();
    let mut wrapped = 0;
    for s in 0..n {
        let poly: Vec<Point2> = (0..=n).map(|i| pts[(s + i) % n]).collect();
        let fit = fit_arcs_sided(&poly, TOL, air_left);
        let walk = wrap_seam(&poly, fit.clone(), TOL, air_left);
        if walk != fit {
            wrapped += 1;
        }
        for q in samples(poly[0], &walk) {
            check(s, q);
        }
    }
    wrapped
}

/// `pts` walked the other way round.
fn reversed(pts: &[Point2]) -> Vec<Point2> {
    pts.iter().rev().copied().collect()
}

/// Distance from `p` to the convex clockwise polygon `m`, 0 inside it.
fn to_core(p: Point2, m: &[Point2]) -> f64 {
    let k = m.len();
    let inside = (0..k).all(|i| {
        let (a, b) = (m[i], m[(i + 1) % k]);
        (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) <= 0.0
    });
    if inside { 0.0 } else { to_model(p, m) }
}

#[test]
fn no_seam_of_a_filleted_pocket_brings_the_cutter_past_its_radius() {
    // The pocket is a convex core grown by its fillet radius R; the
    // cutter of radius r walks the core grown by R - r, so a point of the
    // walk stands r or more off the wall exactly when it stands R - r or
    // less off the core. Each corner arc is concave to the part: its
    // centre is in the air. Climb (clockwise, air right) and conventional.
    let mut rng = Lcg(70_261);
    let mut wrapped = 0;
    for case in 0..16 {
        let k = 3 + case % 4;
        let core = model(&mut rng, k);
        let rho = 0.5 + 9.5 * rng.next();
        let sag = 0.001 + 0.008 * rng.next();
        let pts = grown(&core, rho, sag);
        for (ring, air_left) in [(pts.clone(), Some(false)), (reversed(&pts), Some(true))] {
            wrapped += every_seam(&ring, air_left, |s, q| {
                let d = to_core(q, &core);
                assert!(
                    d <= rho + SINK,
                    "pocket case {case} (k {k}, R - r {rho:.4}, sag {sag:.4}, air left {air_left:?}), seam {s} at ({:.4}, {:.4}): {:.6} mm past the radius",
                    q.x,
                    q.y,
                    d - rho
                );
            });
        }
    }
    assert!(wrapped > 0, "no pocket seam was wrapped: the property read nothing");
}

/// Points on the circle about `c` of radius `rad` from angle `a0` to `a1`
/// (either sense), both ends included, no chord deeper than `sag`.
fn arc_pts(c: Point2, rad: f64, a0: f64, a1: f64, sag: f64) -> Vec<Point2> {
    let step = 2.0 * (1.0 - sag / rad).acos();
    let n = (((a1 - a0).abs() / step).ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f64 / n as f64;
            Point2::new(c.x + rad * a.cos(), c.y + rad * a.sin())
        })
        .collect()
}

/// The L-shaped part (0,0)-(0,40)-(20,40)-(20,20)-(40,20)-(40,0), its
/// inner corner filleted at radius `big`, and the clockwise cutter-centre
/// ring of radius `r` round it: five convex corner arcs and one concave
/// arc of radius `big - r` about the fillet's centre.
fn l_ring(r: f64, big: f64, sag: f64) -> Vec<Point2> {
    use std::f64::consts::FRAC_PI_2;
    let f = Point2::new(20.0 + big, 20.0 + big);
    let p = Point2::new;
    let mut out = arc_pts(p(0.0, 0.0), r, -FRAC_PI_2, -PI, sag);
    out.extend(arc_pts(p(0.0, 40.0), r, PI, FRAC_PI_2, sag));
    out.extend(arc_pts(p(20.0, 40.0), r, FRAC_PI_2, 0.0, sag));
    out.extend(arc_pts(f, big - r, PI, 1.5 * PI, sag));
    out.extend(arc_pts(p(40.0, 20.0), r, FRAC_PI_2, 0.0, sag));
    out.extend(arc_pts(p(40.0, 0.0), r, 0.0, -FRAC_PI_2, sag));
    out
}

/// Distance from `q` (outside the part) to the L part of [`l_ring`].
fn to_l(q: Point2, big: f64) -> f64 {
    let p = Point2::new;
    let edges = [
        (p(0.0, 0.0), p(0.0, 40.0)),
        (p(0.0, 40.0), p(20.0, 40.0)),
        (p(20.0, 40.0), p(20.0, 20.0 + big)),
        (p(20.0 + big, 20.0), p(40.0, 20.0)),
        (p(40.0, 20.0), p(40.0, 0.0)),
        (p(40.0, 0.0), p(0.0, 0.0)),
    ];
    let mut d = edges.iter().map(|&(a, b)| to_seg(q, a, b)).fold(f64::INFINITY, f64::min);
    // The fillet: the quarter circle about f from (20, 20 + big) to (20 + big, 20).
    let f = p(20.0 + big, 20.0 + big);
    if q.x <= f.x && q.y <= f.y {
        d = d.min((dist(q, f) - big).abs());
    }
    d
}

#[test]
fn no_seam_of_an_l_part_brings_the_cutter_inside_its_radius_at_the_inner_fillet() {
    // An outside ring with a concave corner: the inner fillet's arc has
    // its centre in the air. Every seam, climb (air left) and
    // conventional (air right).
    let mut rng = Lcg(70_262);
    let mut wrapped = 0;
    for case in 0..12 {
        let r = 0.5 + 4.5 * rng.next();
        let big = r + 0.5 + 9.5 * rng.next();
        let sag = 0.001 + 0.008 * rng.next();
        let pts = l_ring(r, big, sag);
        for (ring, air_left) in [(pts.clone(), Some(true)), (reversed(&pts), Some(false))] {
            wrapped += every_seam(&ring, air_left, |s, q| {
                let d = to_l(q, big);
                assert!(
                    d >= r - SINK,
                    "L case {case} (r {r:.4}, R {big:.4}, sag {sag:.4}, air left {air_left:?}), seam {s} at ({:.4}, {:.4}): {:.6} mm inside",
                    q.x,
                    q.y,
                    r - d
                );
            });
        }
    }
    assert!(wrapped > 0, "no L seam was wrapped: the property read nothing");
}
