//! A stored hole list checked against the model (#6853): a Drill
//! operation keeps its holes, and a list that no longer matches the part
//! (an old detection, a hole typed by hand) can put a Z hole's mouth
//! under part solid. The cycle then feeds from its R plane down through
//! that solid to the stored mouth - a gouge that no R-plane or reach law
//! sees: with R raised over the solid they pass, and the depth is read
//! from the stored mouth. Each Z hole's axis above its stored entry Z
//! must be air in the part; a hole with part solid over its mouth is
//! refused by name, before the cycle is made. Below the entry the drill
//! cuts as before: a hole entered by hand in a blank model (the model is
//! the plate, the hole is not modelled) is drilled.
//!
//! Boundary rule: a probe line is used only when it passes clear of every
//! facet edge and vertex in XY (by [`PROBE_CLEAR`]). Then each facet is
//! either crossed inside or missed, each surface counts once, and the
//! crossing parity is exact. A line that grazes an edge or a vertex (a
//! facet fan meeting on it) gives no reading; when no probe line of a
//! hole is clear, the hole is refused as not judged.
//!
//! Provenance: point-in-solid by ray crossing parity (the Jordan curve
//! theorem; standard computational geometry texts), the barycentric
//! point-in-triangle test and point-to-segment distance. Our own design
//! notes; no vendor material consulted.

use super::hole::Hole;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

/// The shortest run of solid over a hole's mouth that counts, mm: a
/// skin of rounding at the mouth is not a wrong hole.
const SOLID_RUN: f64 = 0.05;
/// How far each probe line stands off the axis, mm: a recognized hole's
/// axis often passes exactly through a facet vertex (a cone's tip).
const PROBE_OFFSET: f64 = 1e-3;
const PROBE_ANGLES: [f64; 3] = [0.371, 2.473, 4.561];
/// A probe line closer than this to a facet edge or vertex in XY, mm,
/// gives no reading: there the crossing count is not defined. A facet
/// that holds a disc of this radius has more XY area than [`FLAT_AREA`],
/// so a clear probe never skips a facet it crosses.
pub const PROBE_CLEAR: f64 = 1e-6;
/// A facet whose XY projection has less area than this is vertical to
/// the probe and is not crossed by it.
const FLAT_AREA: f64 = 1e-12;

/// What one vertical probe line reads in one body.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reading {
    /// No solid run above the floor.
    Air,
    /// The first run of solid above the floor, (low Z, high Z).
    Solid(f64, f64),
    /// An odd crossing count: an open mesh, no verdict.
    Open,
    /// The line passes within [`PROBE_CLEAR`] of a facet edge or vertex,
    /// or a facet is not finite: the count is not defined.
    Unsure,
}

/// The XY points of a hole's probe lines: [`PROBE_OFFSET`] off the axis
/// (at most a tenth of the radius, never closer than ten times
/// [`PROBE_CLEAR`]) at three odd angles.
#[must_use]
pub fn stored_probe_points(h: &Hole) -> [(f64, f64); 3] {
    let off = if h.radius.is_finite() && h.radius > 0.0 { PROBE_OFFSET.min(0.1 * h.radius) } else { PROBE_OFFSET };
    let off = off.max(10.0 * PROBE_CLEAR);
    PROBE_ANGLES.map(|a| (h.xy.x + off * a.cos(), h.xy.y + off * a.sin()))
}

/// Refuse the first Z hole whose axis, from `entry_z` up, crosses the
/// part `solid` (#6853), or whose solid cannot be judged because no
/// probe line passes clear of the facet edges. `solid` is the finished
/// part the operation must keep; an empty one (a stock source with no
/// part kept) has nothing to judge. A probe that reads an open mesh (an
/// odd crossing count) gives no verdict for its line, so a leaky mesh
/// never refuses a good hole. `bodies` are the facet ranges of a
/// selection of several models: each is its own solid, so its crossings
/// are counted apart; empty is one body.
pub fn stored_holes_in_air(holes: &[Hole], solid: &[Triangle], bodies: &[std::ops::Range<usize>]) -> Result<(), GenError> {
    let whole = 0..solid.len();
    let ranges = if bodies.is_empty() { std::slice::from_ref(&whole) } else { bodies };
    for (i, h) in holes.iter().enumerate() {
        if !(h.xy.x.is_finite() && h.xy.y.is_finite() && h.entry_z.is_finite()) {
            // Left to the cycle's own gate, which refuses it by name.
            continue;
        }
        let mut unsure = false;
        for body in ranges.iter().filter_map(|r| solid.get(r.clone())) {
            match judge_axis(h, body) {
                Reading::Solid(lo, hi) => return Err(solid_refusal(i, h, lo, hi)),
                Reading::Unsure => unsure = true,
                Reading::Air | Reading::Open => {}
            }
        }
        if unsure {
            return Err(GenError::invalid_at(
                format!(
                    "Drill: stored hole {} at ({:.3}, {:.3}), diameter {:.3}: facet edges of the model meet on the \
                     hole axis, so the solid over its entry Z {:.3} cannot be judged - the drill is refused rather \
                     than run unchecked; detect the holes again, or move the hole off the mesh edge, then generate",
                    i + 1,
                    h.xy.x,
                    h.xy.y,
                    2.0 * h.radius,
                    h.entry_z
                ),
                Point3::new(h.xy.x, h.xy.y, h.entry_z),
            ));
        }
    }
    Ok(())
}

fn solid_refusal(i: usize, h: &Hole, lo: f64, hi: f64) -> GenError {
    GenError::invalid_at(
        format!(
            "Drill: stored hole {} at ({:.3}, {:.3}), diameter {:.3}, has solid part over its entry Z {:.3}, \
             from Z {lo:.3} to Z {hi:.3} - the drill would cut through it; the hole list does not match the \
             model (an old detection or a hole entered by hand); detect the holes again, then generate",
            i + 1,
            h.xy.x,
            h.xy.y,
            2.0 * h.radius,
            h.entry_z
        ),
        Point3::new(h.xy.x, h.xy.y, hi),
    )
}

/// One body's verdict on the hole's axis above its entry. A clear probe
/// reads the crossings exactly, so the first clear probe that reads
/// solid decides. Unsure only when no probe is clear.
fn judge_axis(h: &Hole, body: &[Triangle]) -> Reading {
    let mut clear = false;
    for (x, y) in stored_probe_points(h) {
        match column_above(body, x, y, h.entry_z) {
            Reading::Solid(lo, hi) => return Reading::Solid(lo, hi),
            Reading::Unsure => {}
            Reading::Air | Reading::Open => clear = true,
        }
    }
    if clear { Reading::Air } else { Reading::Unsure }
}

/// The reading of the vertical line at (`x`, `y`) above `floor`.
fn column_above(solid: &[Triangle], x: f64, y: f64, floor: f64) -> Reading {
    let mut zs: Vec<f64> = Vec::new();
    for t in solid {
        let ps = [t.a, t.b, t.c];
        if ps.iter().any(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite())) {
            return Reading::Unsure;
        }
        let (lo_x, hi_x) = (t.a.x.min(t.b.x).min(t.c.x), t.a.x.max(t.b.x).max(t.c.x));
        let (lo_y, hi_y) = (t.a.y.min(t.b.y).min(t.c.y), t.a.y.max(t.b.y).max(t.c.y));
        if x < lo_x - PROBE_CLEAR || x > hi_x + PROBE_CLEAR || y < lo_y - PROBE_CLEAR || y > hi_y + PROBE_CLEAR {
            continue;
        }
        if near_edge(t, x, y) {
            return Reading::Unsure;
        }
        if let Some(z) = cross_z(t, x, y) {
            zs.push(z);
        }
    }
    if !zs.len().is_multiple_of(2) {
        return Reading::Open;
    }
    zs.sort_by(f64::total_cmp);
    let (pairs, _) = zs.as_chunks::<2>();
    pairs
        .iter()
        .find_map(|&[z0, z1]| {
            let lo = z0.max(floor);
            (z1 - lo > SOLID_RUN).then_some(Reading::Solid(lo, z1))
        })
        .unwrap_or(Reading::Air)
}

/// True when (`x`, `y`) is within [`PROBE_CLEAR`] of an edge or a vertex
/// of the facet's XY projection (or the distance is not a number).
fn near_edge(t: &Triangle, x: f64, y: f64) -> bool {
    [(t.a, t.b), (t.b, t.c), (t.c, t.a)].iter().any(|(p, q)| {
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let len2 = dx * dx + dy * dy;
        let s = if len2 > 0.0 { (((x - p.x) * dx + (y - p.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let (ex, ey) = (x - (p.x + s * dx), y - (p.y + s * dy));
        let d2 = ex * ex + ey * ey;
        // An undefined distance (NaN) is near.
        d2.is_nan() || d2 < PROBE_CLEAR * PROBE_CLEAR
    })
}

/// The Z where the vertical line at (`x`, `y`) crosses the facet, if it
/// does (barycentric coordinates of the XY projection).
fn cross_z(t: &Triangle, x: f64, y: f64) -> Option<f64> {
    let (a, b, c) = (t.a, t.b, t.c);
    let det = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
    if !det.is_finite() || det.abs() < FLAT_AREA {
        return None;
    }
    let u = ((x - a.x) * (c.y - a.y) - (c.x - a.x) * (y - a.y)) / det;
    let v = ((b.x - a.x) * (y - a.y) - (x - a.x) * (b.y - a.y)) / det;
    if u < 0.0 || v < 0.0 || u + v > 1.0 {
        return None;
    }
    let z = a.z + u * (b.z - a.z) + v * (c.z - a.z);
    z.is_finite().then_some(z)
}

#[cfg(test)]
#[path = "tests_stored_solid.rs"]
mod tests;
