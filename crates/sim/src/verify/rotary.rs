//! The radial field law of `Mode::Rotary` (M13): rest material read in
//! the frame a turned work offers the spindle. Every height-field law
//! of [`super::engine`] stands its columns on world Z, which is the
//! right reading for a tool that comes down from above and the wrong
//! one for a tool lying RADIAL beside a bar: the ball clears the
//! radial column outward from its tip, not the vertical one above it.
//! Here the material is a field over the developed surface - azimuth
//! `θ` and station `v` about the fitted axis - holding, per ray out of
//! the axis, the outermost radius `M(θ, v)` that still stands (the
//! stock's, the part's where no stock is stated) and the part's own
//! `P(θ, v)`, which no cut ever lowers. Material is read SOLID from the
//! axis out to `M` along each ray: a bored or off-axis stock is taken
//! fuller than it is (an over-report, never a hide).
//!
//! The path is replayed in order, each move sampled along its length
//! with the pose the machine holds there - the start on the pose held
//! coming in (the post keeps the tilt modal; a move stating nothing
//! keeps it), the end on the one it states, the letters between lerped
//! as the controller lerps them ([`crate::cl::pose`]). A cutting
//! sample first CARVES: on every ray its flute (the part of the ball in
//! it, the flute cylinder above it) enters below `M` and leaves at or
//! beyond it, `M` drops to where the flute entered - never below `P`.
//! A ball over the end of a short flute cuts nothing (#9852). A flute
//! buried along its ray (cut deeper than its length) carves nothing,
//! so the shank behind it meets what stands. Then the shank and
//! holder bands are checked: a band entering below `M` (less `allow`)
//! is a [`Warning::ShankHit`] - `part` when below `P` too, and the
//! finding names the spot on the standing material and the depth the
//! band's leading edge stands inside it (#6716) - and, on a
//! move that turns, the coordinated samples clean but a sample off
//! the diagonal of (path fraction x turn fraction) striking is the
//! [`Warning::SweepHit`] of law (c3): the head may arrive before or
//! after the table. A rapid carves nothing; any atom of the assembly
//! below `M` less `rapid_allow` (the op's own finish budget: a rapid
//! sliding along the skin its cuts left grazes the scallops, nothing
//! more) is a [`Warning::RapidInStock`]. One warning per move.
//!
//! Limits, stated: the field is sampled at cell centres (rays between
//! them unseen - the cell is the law's resolution), ray-mesh
//! intersection is exact, and the tool's tip shapes are read by their
//! enclosing solids when checking (a bull or point cone as its
//! cylinder) and their enclosed ones when carving (a bull's flat
//! core, a cone not at all) - both directions err toward a warning.
//!
//! The size of each reading's error (#9852):
//! - A declared round stock is read at its true radius: 0. Its mesh of 32
//!   sides is up to 0.0048 x R inside the bar (0.05 mm at R 10, 0.45 mm at
//!   R 94), and a shank rubbed in that metal with no finding.
//! - Each other stock is read as its mesh. A model that stands for a round
//!   is as good as its own sides.
//! - The end of the flute in the ball is a plane: 0.
//! - The cells of width `c`: the ray nearest to the deepest metal of a round
//!   bar is up to `c / 2` beside it, and reads the depth of a flat shank end
//!   up to `c^2 / (8 R)` too small: 0.0008 mm for a 0.25 mm cell at R 10.
//! - An edge of a mesh that is on top is read the same way, `c / 2` beside it:
//!   up to `c / 2 x tan(e)` too small, where `e` is the angle of its side from
//!   square to the ray. A declared round has no such edge.
//! - The end of a round stock standing across the rotary axis is sampled at
//!   cell centres and can read up to `c / 2` too small; the cell width `c`
//!   also grows on a large stock (e.g. at R 150, 0.150 mm deep can read clear)
//!   (#9989).
//! - Each operation is judged from the whole setup stock; material removed by
//!   an earlier operation (such as a rough ahead of a short-flute ball finish)
//!   is not carried into the rotary field (#9989).
//! - Enclosing-cylinder and cell-sampling bounds can hold rare clear slots on
//!   the safe side (2 of 540 measured in #9989: e.g. R 10 shank r 2 flute 3.18,
//!   R 30 shank r 2 flute 4).
//!
//! The flute against the part is the pass beside this one:
//! [`super::rotary_flute`] (#7575).
//!
//! The field itself (cells, carve, conviction and the spot each
//! conviction names) is [`super::rotary_field`].
//!
//! Provenance: the developed (unwrapped) surface of a turned work and
//! radial rest-material reading from public 4-axis / mill-turn CAM
//! literature; the ray geometry is [`super::rotary_geom`]'s (sources
//! cited there). Our own design; no vendor source consulted.

use crate::cl::{angles_to_axis, axis_to_angles, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::probe::Cutter;
use super::rotary_field::{Field, Hit};
use super::types::Warning;
use super::RoundBar;
use super::warning::{unjudged, EnvelopeUnjudgedWhy};

/// The fitted axis of the work, in the path's own (part) frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryAxis {
    pub origin: Point3,
    pub dir: [f64; 3],
}

/// How the radial field law samples and what it excuses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryLaw {
    /// Field cell edge on the material's widest skin, mm.
    pub cell: f64,
    /// Sample spacing along a move, mm.
    pub step: f64,
    /// Penetration excused for the bands, mm (the gouge tolerance).
    pub allow: f64,
    /// Penetration excused for a rapid's flute, mm (the finish budget).
    pub rapid_allow: f64,
}

/// Turn fractions sampled on a move that changes pose (endpoints
/// included - the head may finish its arc before the table arrives).
const TURN_FRACS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// Path fractions the off-diagonal (turn) grid samples.
pub(super) const GRID_PATH: [f64; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
/// Samples per move cap (a move longer than this many steps is sampled
/// coarser, never in an unbounded loop).
pub(super) const MAX_SAMPLES: usize = 2048;

/// The radial field law over one path; ascending, one warning per move.
/// A degenerate axis, field or tool fails closed (#7156): an
/// [`Warning::EnvelopeUnjudged`] naming the refusal, never a pass.
/// `stock` is read as the mesh that it is: [`rotary_hits_in`] reads a round.
pub fn rotary_hits(
    path: &Toolpath,
    ax: &RotaryAxis,
    stock: Option<&[Triangle]>,
    part: &[Triangle],
    cutter: &Cutter,
    law: &RotaryLaw,
) -> Vec<Warning> {
    rotary_hits_in(path, ax, (stock, None), part, cutter, law)
}

/// [`rotary_hits`] in a stock that can be declared as a round: `round` is the
/// bar that `stock` is the mesh of, and it is read in place of the mesh (#9852).
pub fn rotary_hits_in(
    path: &Toolpath,
    ax: &RotaryAxis,
    (stock, round): (Option<&[Triangle]>, Option<RoundBar>),
    part: &[Triangle],
    cutter: &Cutter,
    law: &RotaryLaw,
) -> Vec<Warning> {
    let first_cut = path.moves.iter().position(|m| m.kind != MoveKind::Rapid);
    let atoms = cutter.atoms();
    let Some(mut f) = Field::build(ax, stock, round, part, law.cell) else {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::ScanRefused);
    };
    if atoms.is_empty() || !(law.step.is_finite() && law.step > 0.0) {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let fl = cutter.flute_len;
    let pilot = cutter.pilot_band();
    let mut out = Vec::new();
    let mut at = path.moves.first().map_or(Point3::ZERO, |m| m.from);
    // Letters; the first move starts on its own pose - the path holds
    // no record of the approach that brought the head there (the
    // post's own positioning before the first block), so no turn is
    // invented for it.
    let mut held = path.moves.first().and_then(|m| m.axis).map_or([0.0, 0.0, 0.0f64], axis_to_angles);
    for (i, m) in path.moves.iter().enumerate() {
        if !(m.from.is_finite() && m.to.is_finite()) {
            continue; // the NonFinite law owns it
        }
        let from_pose = held;
        let to_pose = m.axis.map_or(held, axis_to_angles);
        let from = if i == 0 { m.from } else { at };
        let turns = from_pose != to_pose;
        let len = dist(from, m.to);
        let dth = (to_pose[0] - from_pose[0]).abs().max((to_pose[1] - from_pose[1]).abs());
        let n = ((len / law.step).ceil() as usize).max((dth / 2.0).ceil() as usize).clamp(1, MAX_SAMPLES);
        let air = m.kind == MoveKind::Rapid;
        let allow = if air { law.rapid_allow } else { law.allow };
        let mut hit: Option<Hit> = None;
        let k0 = usize::from(i != 0);
        for k in k0..=n {
            let s = k as f64 / n as f64;
            let (tip, a) = (lerp(from, m.to, s), pose(from_pose, to_pose, s));
            if !air {
                f.carve(&atoms, tip, a, fl, pilot);
            }
            if let Some(h) = f.check(&atoms, tip, a, if air { 0.0 } else { fl }, pilot, allow) {
                hit = Some(hit.map_or(h, |prev| prev.join(h)));
            }
        }
        let mut swept: Option<bool> = None;
        if hit.is_none() && turns {
            for &s in &GRID_PATH {
                for &t in &TURN_FRACS {
                    let (tip, a) = (lerp(from, m.to, s), pose(from_pose, to_pose, t));
                    if let Some(h) = f.check(&atoms, tip, a, if air { 0.0 } else { fl }, pilot, allow) {
                        swept = Some(swept.unwrap_or(false) || h.part);
                    }
                }
            }
        }
        match (air, hit, swept) {
            (true, Some(_), _) | (true, None, Some(_)) => out.push(Warning::RapidInStock { at: i }),
            (false, Some(h), _) => {
                // #6716: the finding names the spot and the shortfall -
                // a cell below the part's own surface where the part was
                // touched, else the worst cell the scan read.
                let spot = h.named();
                out.push(Warning::ShankHit { at: i, part: h.part, point: Some(spot.point), short_mm: spot.short_mm })
            }
            (false, None, Some(part)) => out.push(Warning::SweepHit { at: i, part }),
            _ => {}
        }
        at = m.to;
        held = to_pose;
    }
    out
}

/// The axis the letters `deg` hold, lerped `s` of the way from `a` to
/// `b` - each letter on its own straight line, as the controller runs
/// them. Upright when the letters say nothing a vector can hold.
pub(super) fn pose(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
    let l = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s];
    angles_to_axis(l).unwrap_or([0.0, 0.0, 1.0])
}

pub(super) fn lerp(a: Point3, b: Point3, s: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s)
}

pub(super) fn dist(a: Point3, b: Point3) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}

#[cfg(test)]
#[path = "rotary_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "rotary_round_tests.rs"]
mod round_tests;
