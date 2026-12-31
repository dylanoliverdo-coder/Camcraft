//! The wall helix of the V2 Bore (#4889): one unbroken helix of exact half
//! turns on the wall radius, full circles at the bottom and a half circle on
//! and off the wall, planned about the origin and counter-clockwise. The
//! heights are those of the exact helix of the kernel; the entry stage is not
//! used, because it takes no helix that is wider than the tool.
//! Provenance: our own design record `docs/decisions/4889-v2-bore.md`; helical
//! interpolation of a hole with an end mill, with a full circle at the bottom,
//! as in public machine-tool handbooks; two circles are tangent where their
//! centres and the point are on one line (Euclid).

use camcraft_pathkernel::entry::ExactHelix;

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::plunge_law::CORE;

/// The height (mm) above the material where the helix starts.
const AIR: f64 = 0.5;
/// The overlap (mm) of the helix with a hole that was drilled first.
pub(super) const OVERLAP: f64 = 0.1;
/// The most half turns of one helix (the limit of the kernel).
const MAX_HALF_TURNS: f64 = 2048.0;

/// One hole to cut by a helix: the circle of the tool centre on the wall, the tool, and the heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wall {
    pub rc: f64,
    pub r: f64,
    /// The drop for one turn that is asked for: no turn drops more.
    pub pitch: f64,
    /// The highest that the stock can stand over the hole, the lowest place of the tip, the clearance plane.
    pub stands: f64,
    pub tip: f64,
    pub clearance: f64,
    /// Full circles at the bottom: one, and one more as the spring pass.
    pub circles: usize,
    pub feed: f64,
}

/// The half turns of one helix, the height where it starts and the pitch that it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Turns {
    pub halves: f64,
    pub start: f64,
    pub pitch: f64,
}

/// Why one helix cannot cut this hole, as the end of a sentence that starts with the hole. `flute` is the usable edge,
/// `steepest` is the largest angle and true where the maker of the tool states it, `centre` says that the tool cuts at its centre, `open` is the radius that is open down to the lowest stock.
pub(super) fn refusal(w: &Wall, flute: f64, (steepest, stated): (f64, bool), centre: bool, open: f64) -> Option<String> {
    let (rc, r) = (w.rc, w.r);
    if rc > r + 1e-6 && rc - r > open - OVERLAP + 1e-9 {
        let need = (2.0 * (rc - r + OVERLAP) * 1000.0 - 1e-6).ceil() / 1000.0;
        return Some(format!(
            "is too wide for one helix: a core of {:.3} mm would stay. Drill {need:.3} mm or more through its whole depth first, use Rings, or use a larger tool",
            2.0 * (rc - r)
        ));
    }
    if !centre && rc < CORE * r - 1e-6 && open < CORE * r - rc + OVERLAP - 1e-9 {
        let need = (2.0 * (CORE * r - rc + OVERLAP) * 1000.0 - 1e-6).ceil() / 1000.0;
        return Some(format!(
            "is too small for a helix of this tool: it does not cut at its centre, and that would run over the solid axis of the hole. Drill {need:.3} mm or more through its whole depth first, or use a smaller tool or one that cuts at its centre"
        ));
    }
    if flute.is_nan() || w.pitch > flute + 1e-6 {
        return Some(format!("cannot take a helix of {:.3} mm for each turn: that is deeper than the flute ({flute:.3} mm). Use a smaller stepdown", w.pitch));
    }
    let round = std::f64::consts::TAU * rc;
    let angle = w.pitch.atan2(round).to_degrees();
    if steepest <= 0.0 {
        return Some("cannot be cut by a helix: the maker of this tool allows no ramp. Use Rings with a Plunge entry, or another tool".to_string());
    }
    if angle > steepest + 1e-9 {
        // Rounded down: a value that is rounded up would be refused itself.
        let who = if stated { " that the maker of the tool allows" } else { "" };
        let fit = (round * steepest.to_radians().tan() * 1000.0).floor() / 1000.0;
        return Some(format!(
            "needs a helix of {angle:.1} deg, steeper than the {steepest:.1} deg{who}: set the stepdown (the helix pitch) to {fit:.3} mm or less, or use Rings"
        ));
    }
    let halves = turns(w).halves;
    (halves > MAX_HALF_TURNS).then(|| format!("needs {:.0} turns of the helix: use a larger stepdown (the helix pitch)", 0.5 * halves))
}

/// The turns from [`AIR`] over the stock, or from the clearance plane where that is lower, down to the tip. Whole half
/// turns end on the tip, so the helix starts up to half a pitch higher; where that is over the clearance plane the pitch
/// is made a little smaller.
pub(super) fn turns(w: &Wall) -> Turns {
    let least = (w.stands + AIR).min(w.clearance);
    let halves = ((least - w.tip) / (0.5 * w.pitch) - 1e-9).ceil().max(1.0);
    let start = w.tip + 0.5 * w.pitch * halves;
    if start <= w.clearance { Turns { halves, start, pitch: w.pitch } } else { Turns { halves, start: least, pitch: 2.0 * (least - w.tip) / halves } }
}

/// The path of one hole about the origin, from the clearance plane to the clearance plane.
pub(super) fn path(w: &Wall) -> Result<Toolpath, String> {
    let t = turns(w);
    let angle = t.pitch.atan2(std::f64::consts::TAU * w.rc).to_degrees();
    // Under the start by less than any half turn: the count is not one more by a rounding step.
    let helix = ExactHelix::new(Point2::new(0.0, 0.0), w.rc, angle, 0.0, t.start - 1e-6 * t.pitch.min(1.0), w.tip, true).map_err(|e| format!("is refused: {e}"))?;
    if f64::from(helix.half_turns()) != t.halves {
        return Err("has a helix with a wrong count of turns".to_string());
    }
    // On and off the wall by a quarter of the room, or by half the tool where that is less.
    let away = (0.25 * w.rc).min(0.5 * w.r);
    let side = if helix.half_turns().is_multiple_of(2) { 1.0 } else { -1.0 };
    let from = side * (w.rc - 2.0 * away);
    let mut b = PathBuilder::new(Point3::new(from, 0.0, w.clearance));
    b.push(MoveKind::Rapid, Point3::new(from, 0.0, t.start), None);
    let mut arc = |x: f64, z: f64, centre: f64| b.push_arc(MoveKind::Feed, Point3::new(x, 0.0, z), Some(w.feed), Point2::new(centre, 0.0), true);
    arc(side * w.rc, t.start, side * (w.rc - away));
    // Each half turn ends on the X axis: its place is written exactly, its depth comes from the helix.
    let mut x = side * w.rc;
    for a in helix.helix() {
        x = -x;
        arc(x, a.end_depth(), 0.0);
    }
    for _ in 0..2 * w.circles {
        x = -x;
        arc(x, w.tip, 0.0);
    }
    let rise = AIR.min(away).min(0.5 * (w.clearance - w.tip));
    let end = x.signum() * (w.rc - 2.0 * away);
    arc(end, w.tip + rise, x.signum() * (w.rc - away));
    b.push(MoveKind::Rapid, Point3::new(end, 0.0, w.clearance), None);
    Ok(b.finish())
}
