//! Geometry of the read-back: the match tolerances, arc flattening in sweep order, arc quarter points and the point-to-segment distance.
//! Provenance: clean-room, from circle and vector geometry (machine-tool handbook chord sagitta); output step arithmetic of RS-274/NGC (NISTIR 6556) G20/G21 programs.

use std::f64::consts::{PI, TAU};

use camcraft_cl::cl::Move;
pub use camcraft_geometry::geometry::units::Unit;

/// Match tolerance of a `G21` (millimetre) program, mm.
pub const MATCH_TOL_MM_METRIC: f64 = 0.010;
/// Match tolerance of a `G20` (inch) program, mm. Wider, because one output step is 0.00254 mm.
pub const MATCH_TOL_MM_INCH: f64 = 0.020;
/// Chord sagitta of every flatten, mm.
pub const CHORD_TOL_MM: f64 = 0.002;
/// Plan moves searched ahead of the cursor.
pub const WINDOW: usize = 64;
/// Height and length below which two values are the same, mm.
pub const Z_EPS: f64 = 1e-6;

/// The word that selects `unit` in a program.
#[must_use]
pub const fn unit_word(unit: Unit) -> &'static str {
    match unit {
        Unit::Millimeters => "G21",
        Unit::Inches => "G20",
    }
}

/// The match tolerance of a program in `unit`, mm.
#[must_use]
pub const fn match_tol(unit: Unit) -> f64 {
    match unit {
        Unit::Millimeters => MATCH_TOL_MM_METRIC,
        Unit::Inches => MATCH_TOL_MM_INCH,
    }
}

pub(crate) fn to_arr(p: camcraft_cl::geometry::Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

/// The points of one move in travel order: its start, the chord ends of an arc in sweep order
/// (sagitta at most `CHORD_TOL_MM`), and its end. A straight move gives its start and end.
/// Every point is finite; a point that is not is left out.
pub(crate) fn flatten(m: &Move) -> Vec<[f64; 3]> {
    let mut out = vec![to_arr(m.from)];
    if m.arc.is_some() {
        for (_, b) in m.segments3(CHORD_TOL_MM) {
            out.push(to_arr(b));
        }
    }
    let end = to_arr(m.to);
    if out.last() != Some(&end) {
        out.push(end);
    }
    out.retain(|p| p.iter().all(|v| v.is_finite()));
    out
}

/// The points where an arc crosses an axis direction of its own plane (0, 90, 180, 270 degrees
/// from the centre) inside its sweep, at the larger end radius. A degenerate arc, or one whose end
/// points coincide, gives all four points, so an envelope can only grow.
pub(crate) fn arc_extremes(m: &Move) -> Vec<[f64; 3]> {
    let Some(arc) = m.arc else { return Vec::new() };
    let (cu, cv) = arc.plane.center_uv(arc.center);
    let (u0, v0, w0) = arc.plane.uvw(m.from);
    let (u1, v1, w1) = arc.plane.uvw(m.to);
    let r = (u0 - cu).hypot(v0 - cv).max((u1 - cu).hypot(v1 - cv));
    let a0 = (v0 - cv).atan2(u0 - cu);
    let a1 = (v1 - cv).atan2(u1 - cu);
    let raw = if arc.ccw { a1 - a0 } else { a0 - a1 };
    let sweep = raw.rem_euclid(TAU);
    let coincide = (u1 - u0).hypot(v1 - v0) <= Z_EPS;
    let degenerate = !sweep.is_finite() || !r.is_finite() || sweep <= 0.0 || coincide;
    (0..4)
        .filter_map(|k| {
            let theta = f64::from(k) * PI / 2.0;
            let t = (if arc.ccw { theta - a0 } else { a0 - theta }).rem_euclid(TAU);
            if !degenerate && t >= sweep {
                return None;
            }
            let frac = if degenerate { 0.0 } else { t / sweep };
            let w = w0 + (w1 - w0) * frac;
            let p = arc.plane.point(cu + r * theta.cos(), cv + r * theta.sin(), w);
            p.is_finite().then(|| to_arr(p))
        })
        .collect()
}

/// The 3D distance of `p` from the segment `a`..`b`. A segment of length 0 is its point.
pub(crate) fn seg_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let w = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let t = if len2 > 0.0 && len2.is_finite() { ((w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let q = [a[0] + d[0] * t - p[0], a[1] + d[1] * t - p[1], a[2] + d[2] * t - p[2]];
    let dist = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
    if dist.is_finite() {
        dist
    } else {
        f64::INFINITY
    }
}

/// The XY distance of `p` from the segment `a`..`b`, heights ignored.
pub(crate) fn seg_dist_xy(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    seg_dist([p[0], p[1], 0.0], [a[0], a[1], 0.0], [b[0], b[1], 0.0])
}
