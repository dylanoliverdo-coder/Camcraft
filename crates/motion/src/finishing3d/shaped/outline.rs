//! #1531: each facet's outline at one level for a flat or bull-nose
//! Waterline, with every chord held within a stated bound
//! ([`outlines_within`]). Moved from `finishing3d/scan.rs`, whose ball
//! code is unchanged; it is the support scan of `scan::facet_polygon`, one
//! edge at a time.
//!
//! Provenance: Minkowski sums of convex cutter parts with a solid are
//! textbook geometry; the chord bounds below are our own derivation. No
//! vendor material consulted.

use super::super::scan::convex_hull;
use crate::cl::lattice;
use crate::geo2d::{Loop, Point2};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

/// Each facet's outline, in mesh order, with every polygon held within
/// `max_chord` of its true outline, plus the lattice rounding
/// ([`push_edge_outline`] has the law and its limit). The refusals and
/// the facets left out are the ones in `scan::level_region`. The caller unites
/// the outlines, and that rounding is not in this bound. Ball paths keep
/// `scan::level_region`, its coarser chords and its one union. A facet that
/// only skims the ball can still drop out: its outline is then within a
/// few lattice steps of a point or a line.
pub(super) fn outlines_within(
    facets: &[Triangle],
    r: f64,
    cz: f64,
    ds: &[(f64, f64)],
    max_chord: f64,
) -> Result<Vec<Loop>, GenError> {
    let mut loops: Vec<Loop> = Vec::new();
    for f in facets {
        if !(f.a.is_finite() && f.b.is_finite() && f.c.is_finite()) {
            return Err(GenError::Invalid("model has a non-finite facet".into()));
        }
        if let Ok(l) = Loop::new(facet_polygon_within(f, r, cz, ds, max_chord))
            && l.area().abs() > 1e-12
        {
            loops.push(l);
        }
    }
    Ok(loops)
}

/// The points of one edge's own outline (`edge ⊕ ball ∩ plane`), so that
/// their hull stays within `max_chord` of it, plus the lattice rounding.
/// Let `da` be the step between the `ds` directions. They leave a circle
/// of radius `r` a chord `k = r (1 - cos(da / 2))` deep. If `max_chord`
/// is less than `k`, the hull is within `k` instead.
///
/// Each direction's support point comes first. It is exact: the reading
/// along an edge is concave, so a clamp finds its maximum and no tie has
/// to be broken. On an arc whose radius of curvature is at most `q`, the
/// tangent turns by at most `da` between two of them, so the chord is at
/// most `q (1 - cos(da / 2))` deep.
///
/// That is `k` on the circles around the edge's ends. Between those
/// circles the outline is an ellipse, with half axes `r / rise` along the
/// edge and `r` across it. `rise` is the sine of the slope. At the angle
/// `psi`, where `sin(theta) = run sin(psi)`, its radius of curvature is
/// `r cos(theta)^3 / rise^2`. That is too large for the directions alone
/// where `cos(theta)` is over `cos0`. Points there are stepped in `psi`,
/// with both ends of the range included. A step that turns `psi` by `s`
/// has a chord `r (1 - cos(s / 2)) / cos(theta)` deep, with `theta` at
/// the middle of the step.
///
/// The points where the ellipse meets the end circles are always added.
/// On a level edge they are the ends of its straight sides.
fn push_edge_outline(
    [q0, q1]: [Point3; 2],
    cz: f64,
    r: f64,
    ds: &[(f64, f64)],
    max_chord: f64,
    pts: &mut Vec<Point2>,
) {
    if q0.z.max(q1.z) < cz - r || q0.z.min(q1.z) > cz + r {
        return;
    }
    let (dx, dy, ez) = (q1.x - q0.x, q1.y - q0.y, q1.z - q0.z);
    for &(ux, uy) in ds {
        let a = dx * ux + dy * uy;
        let norm = (ez * ez + a * a).sqrt();
        let t = if ez != 0.0 && norm > 0.0 {
            // The stationary point, as in `push_support_dir`.
            let wst = -a * r * ez.signum() / norm;
            ((cz - q0.z - wst) / ez).clamp(0.0, 1.0)
        } else if a > 0.0 {
            1.0
        } else {
            0.0
        };
        let w = cz - (q0.z + ez * t);
        let rho = (r * r - w * w).max(0.0).sqrt();
        pts.push(Point2::new(
            lattice(q0.x + dx * t + rho * ux),
            lattice(q0.y + dy * t + rho * uy),
        ));
    }
    let l_xy = (dx * dx + dy * dy).sqrt();
    if l_xy <= 1e-9 {
        return; // upright: its outline is a circle
    }
    let (ex, ey) = (dx / l_xy, dy / l_xy);
    let len = (l_xy * l_xy + ez * ez).sqrt();
    let (rise, run) = (ez / len, l_xy / len);
    // Both sides of the ellipse at `psi`, from the edge point there.
    let mut push_sides = |x: f64, y: f64, sin_psi: f64| {
        let along = -r * rise * sin_psi;
        let across = r * (1.0 - sin_psi * sin_psi).max(0.0).sqrt();
        let (x, y) = (x + ex * along, y + ey * along);
        pts.push(Point2::new(lattice(x - ey * across), lattice(y + ex * across)));
        pts.push(Point2::new(lattice(x + ey * across), lattice(y - ex * across)));
    };
    let (s0, s1) = ((cz - q0.z) / (r * run), (cz - q1.z) / (r * run));
    for (q, s) in [(q0, s0), (q1, s1)] {
        if s.abs() <= 1.0 {
            push_sides(q.x, q.y, s);
        }
    }
    // 1 - cos(x) is written 2 sin(x / 2)^2, which keeps small angles exact.
    let half_turn = (std::f64::consts::FRAC_PI_2 / ds.len().max(1) as f64).sin();
    let turn = 2.0 * half_turn * half_turn;
    let cos0 = (max_chord * rise * rise / (r * turn)).cbrt();
    // A slope so small that `cos0` underflows to 0 is level.
    if ez == 0.0 || cos0 <= 0.0 || cos0 >= 1.0 {
        return;
    }
    let far = ((1.0 - cos0 * cos0).sqrt() / run).min(1.0);
    let (lo, hi) = (s0.min(s1).max(-far), s0.max(s1).min(far));
    if lo >= hi {
        return;
    }
    let (psi_lo, psi_hi) = (lo.asin(), hi.asin());
    let step = 4.0 * (max_chord * cos0 / (2.0 * r)).sqrt().min(1.0).asin();
    let steps = ((psi_hi - psi_lo) / step).ceil().max(1.0) as usize;
    for k in 0..=steps {
        let s = (psi_lo + (psi_hi - psi_lo) * (k as f64 / steps as f64)).sin();
        let t = ((cz - q0.z - r * run * s) / ez).clamp(0.0, 1.0);
        push_sides(q0.x + dx * t, q0.y + dy * t, s);
    }
}

/// `scan::facet_polygon` with every chord held within `max_chord`.
///
/// On each line across the facet at one height, the support reading is
/// linear, so it is never larger than at an edge. The facet's outline is
/// therefore the hull of its edges' outlines, and the hull of their
/// points is as close to it as each edge's own hull. Scanning each edge
/// by itself also finds a vertex whose tangents turn by less than one
/// direction step. The whole facet's scan can miss that one.
fn facet_polygon_within(
    f: &Triangle,
    r: f64,
    cz: f64,
    ds: &[(f64, f64)],
    max_chord: f64,
) -> Vec<Point2> {
    let mut pts = Vec::with_capacity(3 * (ds.len() + 4));
    for e in [[f.a, f.b], [f.b, f.c], [f.c, f.a]] {
        push_edge_outline(e, cz, r, ds, max_chord, &mut pts);
    }
    convex_hull(&pts)
}
