//! #6168: surface-based sampling inside a mesh facet for [`super::rotary_uncut`].
//! Provenance: original convex polygon half-plane clipping and station-slope
//! bounds for the #6168 Rotary Offset refusal; no vendor material.

use crate::geometry::{Point3, Triangle};

/// One point `(p, v, r)` on a clipped triangle polygon.
#[derive(Clone, Copy)]
struct Sample {
    p: Point3,
    v: f64,
    r: f64,
}

/// Clip a convex polygon (`pts.len() <= 5`) to `eval(s) >= 0.0`.
fn clip_half(pts: &[Sample], eval: impl Fn(Sample) -> f64) -> ([Sample; 6], usize) {
    let mut out = [Sample {
        p: Point3::new(0.0, 0.0, 0.0),
        v: 0.0,
        r: 0.0,
    }; 6];
    let mut len = 0;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (fa, fb) = (eval(a), eval(b));
        if fa >= 0.0 && len < 6 {
            out[len] = a;
            len += 1;
        }
        if (fa >= 0.0) != (fb >= 0.0) && len < 6 {
            let t = (fa / (fa - fb)).clamp(0.0, 1.0);
            out[len] = Sample {
                p: Point3::new(
                    a.p.x + (b.p.x - a.p.x) * t,
                    a.p.y + (b.p.y - a.p.y) * t,
                    a.p.z + (b.p.z - a.p.z) * t,
                ),
                v: a.v + (b.v - a.v) * t,
                r: a.r + (b.r - a.r) * t,
            };
            len += 1;
        }
    }
    (out, len)
}

/// Sample one interior point of `t` inside `[lo, hi]` with blended vertex
/// radius under `floor`, plus its local cover-ray station offset `side`.
#[allow(clippy::too_many_arguments)]
pub(super) fn facet_sample(
    t: &Triangle,
    local: &dyn Fn(Point3) -> (f64, Point3),
    axis_dir: Point3,
    floor: f64,
    (lo, hi): (f64, f64),
    side_max: f64,
    tol: f64,
) -> Option<(Point3, f64, Point3, f64)> {
    let make = |p: Point3| {
        let (v, w) = local(p);
        Sample {
            p,
            v,
            r: w.dot(w).sqrt(),
        }
    };
    let tri = [make(t.a), make(t.b), make(t.c)];
    if tri.iter().all(|s| !s.r.is_finite() || s.r >= floor) {
        return None;
    }
    let vmin = tri[0].v.min(tri[1].v).min(tri[2].v);
    let vmax = tri[0].v.max(tri[1].v).max(tri[2].v);
    if !(vmin.is_finite() && vmax.is_finite()) || vmax <= lo || vmin >= hi {
        return None;
    }
    let (p1, l1) = clip_half(&tri, |s| s.v - lo);
    let (p2, l2) = clip_half(&p1[..l1], |s| hi - s.v);
    let r_min = p2[..l2].iter().map(|s| s.r).fold(f64::INFINITY, f64::min);
    if l2 == 0 || !(r_min.is_finite() && r_min < floor) {
        return None;
    }
    let r_cut = 0.5 * (r_min + floor);
    let (p3, l3) = clip_half(&p2[..l2], |s| r_cut - s.r);
    if l3 == 0 {
        return None;
    }
    let inv = 1.0 / l3 as f64;
    let sum = p3[..l3].iter().fold(Point3::new(0.0, 0.0, 0.0), |a, s| {
        Point3::new(a.x + s.p.x, a.y + s.p.y, a.z + s.p.z)
    });
    let q = Point3::new(sum.x * inv, sum.y * inv, sum.z * inv);
    let (vq, wq) = local(q);
    let rq = p3[..l3].iter().map(|s| s.r).sum::<f64>() * inv;
    let rho = wq.dot(wq).sqrt();
    let clear = floor - rq;
    if !(clear.is_finite() && clear > 0.0 && rho.is_finite() && rho > 1e-12) {
        return None;
    }
    let q_vmin = p3[..l3].iter().map(|s| s.v).fold(f64::INFINITY, f64::min);
    let q_vmax = p3[..l3]
        .iter()
        .map(|s| s.v)
        .fold(f64::NEG_INFINITY, f64::max);
    let dv_bounds = 0.5 * (vq - q_vmin).min(q_vmax - vq);
    // Axially flat at the part's size ([`flat_tol`]): the ray goes a
    // plain `side_max` beside the facet's station.
    let covers = tri.iter().any(|s| s.r >= floor);
    let extent = flat_extent(covers, q_vmax - q_vmin, dv_bounds);
    if !(extent.is_finite() && extent > tol) {
        return Some((q, vq, wq, side_max));
    }
    let n = (t.b - t.a).cross(t.c - t.a);
    let nn = n.dot(n).sqrt();
    if !(nn.is_finite() && nn > 0.0) {
        return Some((q, vq, wq, side_max.min(dv_bounds)));
    }
    let along = n.dot(axis_dir).abs() / nn;
    let across = (n.dot(wq) / (nn * rho)).abs();
    // Only a facet that can cover (it reaches the floor) bounds the ray
    // by its slope: the ray must not read that facet above the floor.
    let s_slope = if !covers || along <= 1e-12 {
        side_max
    } else if across <= 1e-12 {
        0.0
    } else {
        0.5 * clear * across / along
    };
    Some((q, vq, wq, side_max.min(dv_bounds).min(s_slope)))
}

/// The station or radius difference that is rounding noise at this part's
/// size: 1e-12 of the largest coordinate, station, radius or window span.
/// A rotation spreads the stations of a radial face by about 1e-16 of
/// that size, so an exact `0.0` never reads such a face as flat.
pub(super) fn flat_tol(
    facets: &[Triangle],
    local: &dyn Fn(Point3) -> (f64, Point3),
    span: f64,
) -> f64 {
    let scale = facets
        .iter()
        .flat_map(|t| [t.a, t.b, t.c])
        .flat_map(|q| {
            let (v, w) = local(q);
            [q.x, q.y, q.z, v, w.dot(w).sqrt()]
        })
        .filter(|x| x.is_finite())
        .fold(span.abs(), |m, x| m.max(x.abs()));
    scale * 1e-12
}

/// What of a facet must pass [`flat_tol`] for the facet to bound a cover
/// ray. A facet that can cover (it reaches the floor) is flat only when
/// its whole station `extent` is noise. A facet that cannot cover never
/// hides a point by itself: its `bound` only keeps the ray inside the
/// feature, so it is flat as soon as that bound is noise. Thus no facet
/// under the floor gives a ray offset too small to cast.
pub(super) fn flat_extent(covers: bool, extent: f64, bound: f64) -> f64 {
    if covers { extent } else { bound }
}

/// The interior `(lo, hi)` of the station window `[v_lo, v_hi]`: each end
/// moved in by a hair, so what only touches an end is outside. `recess`
/// and [`window_rho_max`] read the same interval.
pub(super) fn interior(v_lo: f64, v_hi: f64) -> Option<(f64, f64)> {
    let span = v_hi - v_lo;
    if !(span.is_finite() && span > 0.0) {
        return None;
    }
    let inset = (span * 1e-9).max(1e-9);
    Some((v_lo + inset, v_hi - inset))
}

/// Maximum blended vertex radius of `facets` inside the window's
/// [`interior`]. A shoulder that only touches a window end is not in it.
pub(super) fn window_rho_max(
    facets: &[Triangle],
    origin: Point3,
    axis_dir: Point3,
    v_lo: f64,
    v_hi: f64,
) -> Option<f64> {
    let (lo, hi) = interior(v_lo, v_hi)?;
    let mut best = 0.0f64;
    let mut any = false;
    for t in facets {
        let make = |p: Point3| {
            let d = p - origin;
            let v = d.dot(axis_dir);
            let w = Point3::new(
                d.x - axis_dir.x * v,
                d.y - axis_dir.y * v,
                d.z - axis_dir.z * v,
            );
            Sample {
                p,
                v,
                r: w.dot(w).sqrt(),
            }
        };
        let tri = [make(t.a), make(t.b), make(t.c)];
        let vmin = tri[0].v.min(tri[1].v).min(tri[2].v);
        let vmax = tri[0].v.max(tri[1].v).max(tri[2].v);
        if !(vmin.is_finite() && vmax.is_finite()) || vmax <= lo || vmin >= hi {
            continue;
        }
        let (p1, l1) = clip_half(&tri, |s| s.v - lo);
        let (p2, l2) = clip_half(&p1[..l1], |s| hi - s.v);
        for s in &p2[..l2] {
            if s.r.is_finite() {
                best = best.max(s.r);
                any = true;
            }
        }
    }
    any.then_some(best)
}
