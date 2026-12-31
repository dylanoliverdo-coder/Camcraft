//! #9769: vertical-line Z spans of swept tilted cylinders and spheres
//! for leaning-cut stock removal (`rapid_stack_lean_cuts`).
//!
//! Provenance: our own analytical XY support and ternary Z-extrema math for
//! swept cylinders and spheres; no vendor material consulted.

use super::tilt_band::line_span;

use crate::geo2d::Point2;
use crate::geometry::Point3;

const TERNARY_ITERS: usize = 40;

/// How well a span is read. The volume that a convex tool sweeps on a straight
/// line is convex, so what stands between two of its points is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Reading {
    /// At three places of the cut: never more than the exact span.
    Inner,
    /// The exact span, by a search over the cut.
    Exact,
}

#[cfg(test)]
thread_local! {
    /// How many places of a cut this thread read: the cost of a point.
    pub(super) static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Count one reading of a cut at one place (tests alone).
fn note_read() {
    #[cfg(test)]
    READS.with(|r| r.set(r.get() + 1));
}

fn linear_le(a0: f64, slope: f64) -> Option<(f64, f64)> {
    if slope == 0.0 {
        (a0 <= 0.0).then_some((0.0, 1.0))
    } else if slope > 0.0 {
        let hi = (-a0 / slope).min(1.0);
        (hi >= 0.0).then_some((0.0, hi))
    } else {
        let lo = (-a0 / slope).max(0.0);
        (lo <= 1.0).then_some((lo, 1.0))
    }
}

fn quad_le(a: f64, b: f64, c: f64) -> Option<(f64, f64)> {
    if a <= 1e-24 {
        return linear_le(c, b);
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let (root, inv) = (disc.sqrt(), 0.5 / a);
    let (lo, hi) = (((-b - root) * inv).max(0.0), ((-b + root) * inv).min(1.0));
    (lo <= hi).then_some((lo, hi))
}

fn intersect(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let ((a0, a1), (b0, b1)) = (a?, b?);
    let (lo, hi) = (a0.max(b0), a1.min(b1));
    (lo <= hi).then_some((lo, hi))
}

fn convex_union(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> Option<(f64, f64)> {
    match (a, b) {
        (Some((a0, a1)), Some((b0, b1))) => Some((a0.min(b0), a1.max(b1))),
        (x, None) | (None, x) => x,
    }
}

fn cylinder_t_range(
    (dx0, dy0): (f64, f64),
    (vx, vy): (f64, f64),
    a: [f64; 3],
    (s0, s1): (f64, f64),
    r: f64,
) -> Option<(f64, f64)> {
    let h = a[0].hypot(a[1]);
    if h <= 1e-12 {
        return quad_le(vx * vx + vy * vy, -2.0 * (dx0 * vx + dy0 * vy), dx0 * dx0 + dy0 * dy0 - r * r);
    }
    let (ex, ey, az) = (a[0] / h, a[1] / h, a[2]);
    let (a0, va) = (dx0 * ex + dy0 * ey, -(vx * ex + vy * ey));
    let (b0, vb) = (-dx0 * ey + dy0 * ex, -(-vx * ey + vy * ex));
    let strip = intersect(linear_le(b0 - r, vb), linear_le(-b0 - r, -vb))?;
    let cap_side = |s: f64, keep_ge: bool| {
        let off = a0 - s * h;
        let half = if keep_ge { linear_le(-off, -va) } else { linear_le(off, va) };
        let cap = quad_le(va * va + az * az * vb * vb, 2.0 * (off * va + az * az * b0 * vb), off * off + az * az * (b0 * b0 - r * r));
        convex_union(half, cap)
    };
    intersect(intersect(Some(strip), cap_side(s0, true)), cap_side(s1, false))
}

/// Z-interval cleared at `q` by a tilted cylinder `(s0..s1, r)` swept along `p0..p1`.
#[allow(clippy::too_many_arguments)]
pub(super) fn swept_cyl_span(p0: Point3, p1: Point3, a: [f64; 3], s0: f64, s1: f64, r: f64, q: Point2, how: Reading) -> Option<(f64, f64)> {
    let (vx, vy, vz) = (p1.x - p0.x, p1.y - p0.y, p1.z - p0.z);
    let (dx0, dy0) = (q.x - p0.x, q.y - p0.y);
    if vx == 0.0 && vy == 0.0 {
        note_read();
        let (u_lo, u_hi) = line_span(&a, s0, r, s1 - s0, dx0, dy0)?;
        return Some((p0.z.min(p1.z) + u_lo, p0.z.max(p1.z) + u_hi));
    }
    let (t_lo, t_hi) = cylinder_t_range((dx0, dy0), (vx, vy), a, (s0, s1), r)?;
    optimize_span(t_lo, t_hi, how, |t| line_span(&a, s0, r, s1 - s0, dx0 - t * vx, dy0 - t * vy).map(|(lo, hi)| (p0.z + t * vz + lo, p0.z + t * vz + hi)))
}

/// Z-interval cleared at `q` by a ball sphere of radius `r` at `tip + off * a` swept along `p0..p1`.
pub(super) fn swept_ball_span(p0: Point3, p1: Point3, a: [f64; 3], off: f64, r: f64, q: Point2, how: Reading) -> Option<(f64, f64)> {
    let (cx0, cy0, cz0) = (p0.x + off * a[0], p0.y + off * a[1], p0.z + off * a[2]);
    let (vx, vy, vz) = (p1.x - p0.x, p1.y - p0.y, p1.z - p0.z);
    let (dx0, dy0) = (q.x - cx0, q.y - cy0);
    let (t_lo, t_hi) = quad_le(vx * vx + vy * vy, -2.0 * (dx0 * vx + dy0 * vy), dx0 * dx0 + dy0 * dy0 - r * r)?;
    let r2 = r * r;
    optimize_span(t_lo, t_hi, how, |t| {
        let d2 = (dx0 - t * vx).powi(2) + (dy0 - t * vy).powi(2);
        (d2 <= r2 + 1e-12 * r2).then(|| {
            let dz = (r2 - d2).max(0.0).sqrt();
            (cz0 + t * vz - dz, cz0 + t * vz + dz)
        })
    })
}

fn optimize_span(t_lo: f64, t_hi: f64, how: Reading, eval: impl Fn(f64) -> Option<(f64, f64)>) -> Option<(f64, f64)> {
    let (mut min_z, mut max_z) = (f64::INFINITY, f64::NEG_INFINITY);
    let update = |t: f64, min_z: &mut f64, max_z: &mut f64| {
        note_read();
        if let Some((lo, hi)) = eval(t) {
            *min_z = min_z.min(lo);
            *max_z = max_z.max(hi);
        }
    };
    update(t_lo, &mut min_z, &mut max_z);
    update(t_hi, &mut min_z, &mut max_z);
    if how == Reading::Inner {
        update(0.5 * (t_lo + t_hi), &mut min_z, &mut max_z);
        return (min_z <= max_z && min_z.is_finite() && max_z.is_finite()).then_some((min_z, max_z));
    }
    for find_min in [true, false] {
        let (mut l, mut r) = (t_lo, t_hi);
        for _ in 0..TERNARY_ITERS {
            let (m1, m2) = (l + (r - l) / 3.0, r - (r - l) / 3.0);
            note_read();
            note_read();
            match (eval(m1), eval(m2)) {
                (Some((lo1, hi1)), Some((lo2, hi2))) => {
                    min_z = min_z.min(lo1).min(lo2);
                    max_z = max_z.max(hi1).max(hi2);
                    let take_left = if find_min { lo1 <= lo2 } else { hi1 >= hi2 };
                    if take_left { r = m2; } else { l = m1; }
                }
                (Some((lo1, hi1)), None) => {
                    min_z = min_z.min(lo1);
                    max_z = max_z.max(hi1);
                    r = m2;
                }
                (None, Some((lo2, hi2))) => {
                    min_z = min_z.min(lo2);
                    max_z = max_z.max(hi2);
                    l = m1;
                }
                (None, None) => break,
            }
        }
        update(0.5 * (l + r), &mut min_z, &mut max_z);
    }
    (min_z <= max_z && min_z.is_finite() && max_z.is_finite()).then_some((min_z, max_z))
}
