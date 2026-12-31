//! Issue #9460: the metal that a level cut of a bull or ball mill surely took off a region.
//!
//! Over a rectangle whose farthest point is `d` from the path of the cutter, all metal above
//! the tip plus the rise of the corner at `d` is gone. In the flat of the bottom the rise is
//! zero, and the cut is as a cut of a flat end mill. Outside of it some metal under the rise
//! can be gone too: how much is not said, so the region is never read as full there.
//!
//! A ramp, a tapered cutter, a corner larger than the cutter and a cut that is seen from its
//! side give no proof.
//!
//! Provenance: our own geometry (the distance to a segment is convex, so a rectangle has its
//! farthest point at a corner; the floor is `dexel_bull::corner_floor`); no vendor material.

use super::carry_boundary_prune::{CutRegion, box_in_arc_sweep, dist2d_seg};
use super::carry_history::Cut;
use super::dexel_arc::ArcSweep;
use super::dexel_bull::corner_floor;
use crate::cl::Move;
use crate::geometry::Point3;

/// Added to each distance, so that a rounding never makes the rise too low (mm).
const PAD: f64 = 1e-9;

/// What `cut` takes off the rectangle `x`, `y` at each one of `offsets`, or grown by `xy_tol`.
pub(super) fn round_effect(cut: &Cut, x: (f64, f64), y: (f64, f64), xy_tol: f64, offsets: &[(f64, f64)]) -> CutRegion {
    let (m, r) = (&cut.profile.motion, cut.profile.radius);
    let Some(corner) = cut.profile.round_corner() else { return CutRegion::Straddles };
    let q = cut.frame.q[2];
    if m.from.z != m.to.z || q[0] != 0.0 || q[1] != 0.0 || q[2] == 0.0 {
        return CutRegion::Straddles;
    }
    let grown = farthest(cut, m, (x.0 - xy_tol, x.1 + xy_tol), (y.0 - xy_tol, y.1 + xy_tol));
    let moved = offsets.iter().filter_map(|&(dx, dy)| farthest(cut, m, (x.0 + dx, x.1 + dx), (y.0 + dy, y.1 + dy)));
    let Some(d) = grown.into_iter().chain(moved).map(|d| d + PAD).filter(|d| *d <= r).reduce(f64::min) else {
        return CutRegion::Straddles;
    };
    let z = cut.frame.apply(Point3::new(0.0, 0.0, corner_floor(m.from.z, d, r, corner))).z;
    let (u0, u1) = if q[2] > 0.0 { (z, f64::INFINITY) } else { (f64::NEG_INFINITY, z) };
    if d <= r - corner { CutRegion::UniformRemove(u0, u1) } else { CutRegion::RemovesOver(u0, u1) }
}

/// The distance from the path of `m` that no point of the rectangle is beyond; `None` where
/// that is not known.
fn farthest(cut: &Cut, m: &Move, x: (f64, f64), y: (f64, f64)) -> Option<f64> {
    let at = [(x.0, y.0), (x.1, y.0), (x.0, y.1), (x.1, y.1)].map(|(px, py)| cut.frame.back(Point3::new(px, py, 0.0)));
    let most = |d: &dyn Fn(Point3) -> f64| at.iter().map(|p| d(*p)).fold(0.0, f64::max);
    let Some(arc) = m.arc else {
        return Some(most(&|p| dist2d_seg(p.x, p.y, m.from.x, m.from.y, m.to.x, m.to.y)));
    };
    let sw = ArcSweep::of(m, arc).filter(|_| arc.plane.is_xy())?;
    let span = |v: [f64; 4]| (v.into_iter().fold(f64::INFINITY, f64::min), v.into_iter().fold(f64::NEG_INFINITY, f64::max));
    let (rx, ry) = (span(at.map(|p| p.x)), span(at.map(|p| p.y)));
    let near = |a: (f64, f64), o: f64| (a.0 - o).max(o - a.1).max(0.0);
    let far = |a: (f64, f64), o: f64| (o - a.0).abs().max((o - a.1).abs());
    let ring = (sw.rad - near(rx, sw.ox).hypot(near(ry, sw.oy))).max(far(rx, sw.ox).hypot(far(ry, sw.oy)) - sw.rad);
    // The disc at each end of the arc, and the ring that it sweeps.
    let ends = [sw.from, sw.to].map(|e| far(rx, e.x).hypot(far(ry, e.y)));
    [ends[0], ends[1], ring.max(0.0)].into_iter().filter(|d| box_in_arc_sweep(&sw, d + PAD, rx, ry)).reduce(f64::min)
}

#[cfg(test)]
#[path = "carry_round_cut_tests.rs"]
mod tests;
