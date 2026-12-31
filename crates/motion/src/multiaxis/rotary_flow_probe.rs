//! The mesh probes of the Rotary Flow push-out (#2824; split out of
//! the pass module for #6600 and #6461): each facet's axis-aligned box,
//! the reach screen of a station's radial corridor and the unsigned
//! distance from a ball centre to the mesh
//! (the clearance oracle). The distance is UNSIGNED: it cannot tell a
//! centre in the air from one buried deeper than a ball radius inside
//! the solid, so the push-out also floors each station at the radial
//! drop's own touch (`ball_center`).
//!
//! Provenance: axis-aligned box screening is textbook broad-phase
//! collision culling; the closest-point oracle is the codebase's own
//! finishing law. No vendor material consulted.

use crate::finishing3d::closest_pt_tri;
use crate::geometry::{Point3, Triangle};

/// Each facet's axis-aligned box: the cheap reach screen of the
/// drive-curve walk (curve.rs's own law), spelled for the push-out's
/// swept corridor.
pub(super) fn boxes_of(facets: &[Triangle]) -> Vec<[f64; 6]> {
    facets
        .iter()
        .map(|f| {
            [
                f.a.x.min(f.b.x.min(f.c.x)),
                f.a.y.min(f.b.y.min(f.c.y)),
                f.a.z.min(f.b.z.min(f.c.z)),
                f.a.x.max(f.b.x.max(f.c.x)),
                f.a.y.max(f.b.y.max(f.c.y)),
                f.a.z.max(f.b.z.max(f.c.z)),
            ]
        })
        .collect()
}

/// The facet indices whose boxes come within `reach` of the corridor
/// between world points `lo` and `hi` (the ball's whole push range).
pub(super) fn near(boxes: &[[f64; 6]], lo: Point3, hi: Point3, reach: f64) -> Vec<usize> {
    let (x0, x1) = (lo.x.min(hi.x) - reach, lo.x.max(hi.x) + reach);
    let (y0, y1) = (lo.y.min(hi.y) - reach, lo.y.max(hi.y) + reach);
    let (z0, z1) = (lo.z.min(hi.z) - reach, lo.z.max(hi.z) + reach);
    boxes
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            x1 >= b[0] && x0 <= b[3] && y1 >= b[1] && y0 <= b[4] && z1 >= b[2] && z0 <= b[5]
        })
        .map(|(i, _)| i)
        .collect()
}

/// The smallest distance from `q` to the mesh over the screened set
/// `idx` (infinite in empty air - an air station is clear by default).
pub(super) fn mesh_dist(q: Point3, facets: &[Triangle], idx: &[usize]) -> f64 {
    idx.iter()
        .filter_map(|&i| facets.get(i))
        .map(|f| {
            let d = q - closest_pt_tri(q, &[f.a, f.b, f.c]);
            d.dot(d).sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}
