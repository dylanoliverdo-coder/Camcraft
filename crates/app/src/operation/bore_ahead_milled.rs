//! Flat end mill bore-clearance proof (`milled_open`, #9907).
//!
//! Split from `bore_ahead.rs` for AGENTS.md's 400-line limit. Provenance: our
//! own move-swept lattice check over flat end mill cut moves; no vendor
//! material consulted.

use super::Z_SLACK;
use crate::cl::MoveKind;
use crate::drilling::Hole;
use crate::rest::MillAhead;

/// Lattice spacing (mm) that [`milled_open`] checks. Half its diagonal is
/// below `BORE_MARGIN`, so a hole milled to the bore diameter passes.
const MILL_STEP: f64 = 0.1;

/// Whether flat end mills ahead swept the full disc of radius `r` about
/// `hole` at `low` or deeper, outside the `drilled` radius already opened
/// by a drill ahead (#9907). Read from the moves, never from a grid cell,
/// so the answer is independent of stock size (#7454). Every sample point
/// must lie inside a mill by half the lattice diagonal so no gap can stand
/// between samples.
pub(crate) fn milled_open(mills: &[MillAhead], hole: &Hole, r: f64, drilled: f64, low: f64) -> bool {
    if ![r, low, drilled, hole.xy.x, hole.xy.y].iter().all(|v| v.is_finite())
        || !(r > 0.0 && drilled >= 0.0 && r <= 200.0)
    {
        return false;
    }
    let guard = MILL_STEP * std::f64::consts::FRAC_1_SQRT_2;
    let cuts: Vec<(&crate::cl::Move, f64)> = mills
        .iter()
        .filter(|m| m.radius.is_finite() && m.radius > guard)
        .flat_map(|m| m.moves.iter().map(|v| (v, m.radius - guard)))
        .filter(|(v, reach)| {
            let finite = [v.from.x, v.from.y, v.from.z, v.to.x, v.to.y, v.to.z].iter().all(|c| c.is_finite());
            let upright = v.rotary.is_none()
                && v.axis.is_none_or(|a| a.iter().all(|c| c.is_finite()) && a[2] > 1.0 - 1e-12);
            let flat = v.arc.is_none_or(|a| a.plane == crate::cl::ArcPlane::Xy);
            finite
                && v.kind != MoveKind::Rapid
                && upright
                && flat
                && v.from.z.max(v.to.z) <= low + Z_SLACK
                && off_axis(v, hole.xy.x, hole.xy.y) <= r + reach
        })
        .collect();
    if cuts.is_empty() {
        return false;
    }
    let n = (r / MILL_STEP).ceil() as i64;
    (-n..=n).all(|i| {
        (-n..=n).all(|j| {
            let (dx, dy) = (i as f64 * MILL_STEP, j as f64 * MILL_STEP);
            let out = dx.hypot(dy);
            if out > r + guard || out + guard <= drilled {
                return true;
            }
            // A point just outside the disc guards the rim, projected onto it.
            let k = if out > r { r / out } else { 1.0 };
            let (x, y) = (hole.xy.x + dx * k, hole.xy.y + dy * k);
            cuts.iter().any(|(v, reach)| off_axis(v, x, y) <= *reach)
        })
    })
}

/// XY distance (mm) from `(x, y)` to the tool centre's ride along a move
/// (a straight segment or an XY arc). Non-finite or malformed arcs return
/// `f64::INFINITY`.
fn off_axis(m: &crate::cl::Move, x: f64, y: f64) -> f64 {
    if !(m.from.x.is_finite() && m.from.y.is_finite() && m.to.x.is_finite() && m.to.y.is_finite()) {
        return f64::INFINITY;
    }
    let ends = (m.from.x - x).hypot(m.from.y - y).min((m.to.x - x).hypot(m.to.y - y));
    let Some(arc) = m.arc else {
        let (ux, uy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let len2 = ux * ux + uy * uy;
        if len2 <= 0.0 {
            return ends;
        }
        let t = (((x - m.from.x) * ux + (y - m.from.y) * uy) / len2).clamp(0.0, 1.0);
        return (m.from.x + t * ux - x).hypot(m.from.y + t * uy - y);
    };
    if !(arc.center.x.is_finite() && arc.center.y.is_finite()) {
        return f64::INFINITY;
    }
    let ra = (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y);
    let rb = (m.to.x - arc.center.x).hypot(m.to.y - arc.center.y);
    if !ra.is_finite() || !rb.is_finite() || ra <= f64::EPSILON || (ra - rb).abs() > 1e-3 {
        return f64::INFINITY;
    }
    let angle = |px: f64, py: f64| (py - arc.center.y).atan2(px - arc.center.x);
    let turn = std::f64::consts::TAU;
    let (a0, a1, at) = (angle(m.from.x, m.from.y), angle(m.to.x, m.to.y), angle(x, y));
    let (sweep, on) = if arc.ccw {
        ((a1 - a0).rem_euclid(turn), (at - a0).rem_euclid(turn))
    } else {
        ((a0 - a1).rem_euclid(turn), (a0 - at).rem_euclid(turn))
    };
    if sweep <= 0.0 || on > sweep {
        return ends;
    }
    (((x - arc.center.x).hypot(y - arc.center.y) - ra).abs() + (ra - rb).abs()).min(ends)
}
