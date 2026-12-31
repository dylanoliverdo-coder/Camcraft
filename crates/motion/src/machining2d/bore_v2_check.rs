//! The proofs of the V2 Bore (#4889) on the FINAL moves: the wall helix of one
//! hole, and the joined path of all holes. They read the emitted moves, the
//! circle, the tool and the stock, never the plan of the path. The levels of
//! Rings are proved by the V2 Circular (`circular_v2_check`). A claim that does
//! not hold is a refusal.
//! Provenance: our own design record `docs/decisions/4889-v2-bore.md`; the drop
//! of a helix for each turn is elementary geometry.

use std::f64::consts::TAU;
use std::ops::Range;

use super::super::check::column_clear;
use super::super::path::wall_margin;
use super::helix::OVERLAP;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::machining2d::Band;
use crate::plunge_law::CORE;

/// The rounding (mm) that the moves may have against the exact circle.
const EXACT: f64 = 2e-6;
const SAME_Z: f64 = 1e-6;
/// The most that the last arc rises off the bottom (mm).
const RISE: f64 = 0.5;

/// What the proofs know of one hole that is cut by a helix.
pub(super) struct Facts<'a> {
    pub at: Point2,
    pub rc: f64,
    pub r: f64,
    /// The highest that the stock over the hole can stand, and the place of the tip at the bottom.
    pub stands: f64,
    pub tip: f64,
    pub clearance: f64,
    pub pitch: f64,
    /// The largest angle (degrees) of the helix.
    pub steepest: f64,
    pub circles: usize,
    pub feed: f64,
    pub climb: bool,
    /// The radius that is open down to the lowest stock before the operation.
    pub open: f64,
    /// The tool cuts at its centre.
    pub centre: bool,
    /// Each band of the tool, the flute first, with the top of the stock that it can reach.
    pub bands: &'a [(&'a Band, f64)],
}

impl Facts<'_> {
    fn off(&self, q: crate::geometry::Point3) -> f64 {
        (q.x - self.at.x).hypot(q.y - self.at.y)
    }
}

/// What a hole is doing: on its way in over the stock, in the helix, at the bottom, away from the wall.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    In,
    Helix,
    Bottom,
    Off,
}

/// One feed: an arc at the cut feed, inside the wall and of the right hand, in the order in, helix, bottom, off.
fn feed(m: &Move, f: &Facts<'_>, phase: Phase, turned: &mut f64) -> Result<Phase, String> {
    let place = format!("X{:.3} Y{:.3} Z{:.3}", m.to.x, m.to.y, m.to.z);
    if m.feed != Some(f.feed) {
        return Err(format!("planned a cut at the wrong feed at {place}"));
    }
    let Some(a) = m.arc else { return Err(format!("planned a straight cut at {place}")) };
    if a.ccw != f.climb {
        return Err(format!("turns the wrong way round at {place}"));
    }
    let (off, radius) = ((a.center.x - f.at.x).hypot(a.center.y - f.at.y), (m.from.x - a.center.x).hypot(m.from.y - a.center.y));
    let end = (m.to.x - a.center.x).hypot(m.to.y - a.center.y);
    if off + radius.max(end) > f.rc + EXACT {
        return Err(format!("planned a move over the wall at {place}"));
    }
    if m.from.z.min(m.to.z) < f.tip - SAME_Z {
        return Err(format!("planned a move under the bottom at {place}"));
    }
    let on_wall = off <= EXACT && (radius - f.rc).abs() <= EXACT && (end - f.rc).abs() <= EXACT;
    let (sweep, drop) = (a.radius_sweep(m.from, m.to).1, m.from.z - m.to.z);
    if drop > 1e-9 {
        if !on_wall || !matches!(phase, Phase::In | Phase::Helix) {
            return Err(format!("planned a descent that is not the one helix on the wall at {place}"));
        }
        if phase == Phase::In && m.from.z < f.stands - SAME_Z {
            return Err(format!("starts the helix at Z{:.3}, in the stock that can stand up to Z{:.3}", m.from.z, f.stands));
        }
        let pitch = drop / sweep * TAU;
        if pitch > f.pitch + 1e-5 || drop.atan2(f.rc * sweep).to_degrees() > f.steepest + 0.01 {
            return Err(format!("planned a helix of {pitch:.3} mm for each turn at {place}"));
        }
        return Ok(Phase::Helix);
    }
    if drop >= -1e-9 {
        if phase == Phase::In && m.from.z >= f.stands - SAME_Z {
            return Ok(Phase::In);
        }
        if on_wall && matches!(phase, Phase::Helix | Phase::Bottom) && (m.to.z - f.tip).abs() <= SAME_Z {
            *turned += sweep;
            return Ok(Phase::Bottom);
        }
        return Err(format!("planned a flat cut that is no circle at the bottom at {place}"));
    }
    if phase == Phase::Bottom && (m.from.z - f.tip).abs() <= SAME_Z && -drop <= RISE + SAME_Z {
        return Ok(Phase::Off);
    }
    Err(format!("planned a cut upwards at {place}"))
}

/// One rapid: across only at the clearance plane; down only over the stock and in the open column; up not at the wall.
fn rapid(m: &Move, f: &Facts<'_>, phase: Phase) -> Result<(), String> {
    let low = m.from.z.min(m.to.z);
    if (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9 && low < f.clearance - SAME_Z {
        return Err(format!("planned a rapid across at Z{low:.3}, under the clearance plane"));
    }
    if m.to.z < m.from.z {
        if phase != Phase::In || low < f.stands - SAME_Z {
            return Err(format!("planned a rapid down to Z{low:.3}, into the stock that can stand up to Z{:.3}", f.stands));
        }
        if let Some(b) = column_clear(f.bands, f.off(m.to), low, f.rc + f.r) {
            return Err(format!("planned a rapid down to Z{low:.3} where the {} (Ø{:.1}) would touch the wall", b.name, 2.0 * b.r));
        }
    } else if f.off(m.from) > f.rc - wall_margin(f.rc) + EXACT || !matches!(phase, Phase::Off | Phase::In) {
        return Err("planned a lift on the wall".to_string());
    }
    Ok(())
}

fn ends_clear(path: &Toolpath, clearance: f64) -> bool {
    [path.start(), path.end()].into_iter().all(|p| p.is_some_and(|p| (p.z - clearance).abs() < SAME_Z))
}

/// Each claim on the path of one hole that is cut by a helix; the first one that does not hold, as text.
pub(super) fn judge(path: &Toolpath, f: &Facts<'_>) -> Result<(), String> {
    if !path.all_finite() || !path.is_chained() {
        return Err("does not make one path".to_string());
    }
    if !ends_clear(path, f.clearance) {
        return Err("does not start and end at the clearance plane".to_string());
    }
    if path.moves.iter().any(|m| m.from.z.max(m.to.z) > f.clearance + SAME_Z) {
        return Err("planned a move over the clearance plane".to_string());
    }
    if f.rc - f.r > EXACT && f.rc - f.r > f.open - OVERLAP + EXACT {
        return Err(format!("would leave a core of {:.3} mm", 2.0 * (f.rc - f.r)));
    }
    if !f.centre && f.rc < CORE * f.r - EXACT && f.open < CORE * f.r - f.rc + OVERLAP - EXACT {
        return Err("would run its centre, which does not cut, over the solid axis".to_string());
    }
    let (mut phase, mut turned) = (Phase::In, 0.0);
    for m in &path.moves {
        if m.kind == MoveKind::Rapid {
            rapid(m, f, phase)?;
        } else {
            phase = feed(m, f, phase, &mut turned)?;
        }
    }
    if phase != Phase::Off {
        return Err("does not leave the wall".to_string());
    }
    if (turned - TAU * f.circles as f64).abs() > 1e-6 {
        return Err(format!("cuts {:.3} circles at the bottom and not {}", turned / TAU, f.circles));
    }
    Ok(())
}

/// The joined path: `holes` holds the axis, the largest place of the tool centre and the moves of each hole, in the order
/// cut. Each feed is in its own hole, each way between two holes is one rapid at the clearance plane.
pub(super) fn joined(path: &Toolpath, holes: &[(Point2, f64, Range<usize>)], clearance: f64) -> Result<(), String> {
    if !path.all_finite() || !path.is_chained() || !ends_clear(path, clearance) {
        return Err("does not make one path from clearance to clearance".to_string());
    }
    let mut next = 0;
    for (at, rc, span) in holes {
        let (Some(between), Some(own)) = (path.moves.get(next..span.start), path.moves.get(span.clone())) else {
            return Err("does not hold each hole".to_string());
        };
        if between.iter().any(|m| m.kind != MoveKind::Rapid || m.from.z.min(m.to.z) < clearance - SAME_Z) {
            return Err("does not cross between two holes at the clearance plane".to_string());
        }
        let off = |q: crate::geometry::Point3| (q.x - at.x).hypot(q.y - at.y) > rc + EXACT;
        if own.is_empty() || own.iter().any(|m| off(m.from) || off(m.to)) {
            return Err(format!("cuts outside the hole at ({:.3}, {:.3})", at.x, at.y));
        }
        next = span.end;
    }
    if next == path.moves.len() { Ok(()) } else { Err("has more moves than its holes".to_string()) }
}
