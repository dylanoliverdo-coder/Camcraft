//! #7370: the capsules that the tool's disc sweeps along a plan, and the
//! stock read under them, for the level read of the 2D arms in place of the
//! plan's XY box. Provenance: our own design notes; the capsule of a chord
//! grown by the tool radius is standard computational geometry. No vendor
//! material.

use std::f64::consts::TAU;

use super::{Point2, PriorCell, Toolpath, arc_radii};
use crate::cl::{ArcPlane, Move};
use crate::geometry::Point3;
use crate::stock_sim::{Capsule, SweptTop};

/// The path note when the sweep of a plan is too long to read, and stock
/// over the Top stands in its box.
pub(super) const BOX_READ_NOTE: &str = "Stock at start: the path is too long to read the stock along it, so the levels read the stock over \
     the whole box of the path. A pass at Top Z can run in air";

/// The most capsules one read holds: a bound of its memory (80 MB).
const MAX_CAPSULES: usize = 2_000_000;

/// The capsules that hold the tool's disc of radius `r` along `mv` in XY:
/// one for each chord, grown by the chord's sagitta on an XY arc that
/// turns by `turn` or less. `None` for a vertical-plane arc and an arc
/// with no radius.
pub(super) fn chord_sweeps(mv: &Move, r: f64, turn: f64) -> Option<Vec<Capsule>> {
    let chords = mv.chords(0.01);
    let extra = match mv.arc {
        None => 0.000_001, // Include sub-micron segments collapsed by capsule_region.
        Some(arc) if arc.plane.is_xy() => {
            let (radius, mismatch) = arc_radii(mv)?;
            // The chords span equal angles. Bound the actual sagitta even
            // if tessellation was capped.
            let half_angle = turn * 0.5 / chords.len() as f64;
            radius * (2.0 * (half_angle * 0.5).sin().powi(2)) + 2.0 * mismatch + 0.000_001
        }
        Some(_) => return None,
    };
    (!chords.is_empty()).then(|| chords.into_iter().map(|(a, b)| Capsule { a, b, r: r + extra }).collect())
}

/// The angle that an XY arc turns by, in its own direction. A full turn for
/// an arc that ends where it starts, and for a move that is no arc.
fn arc_turn(mv: &Move) -> f64 {
    let Some(arc) = mv.arc else { return TAU };
    let angle = |p: Point3| (p.y - arc.center.y).atan2(p.x - arc.center.x);
    let forward = if arc.ccw { angle(mv.to) - angle(mv.from) } else { angle(mv.from) - angle(mv.to) }.rem_euclid(TAU);
    if forward > 1e-9 { forward } else { TAU }
}

/// The capsule of a vertical-plane arc: its whole circle along its own
/// axis, at the middle of its travel across it, grown by half that travel.
fn upright_arc_sweep(mv: &Move, r: f64) -> Option<Capsule> {
    let arc = mv.arc?;
    let rad = arc_radii(mv)?.0;
    let (lo, hi) = (arc.center.x - rad, arc.center.x + rad);
    let across = |from: f64, to: f64| ((from + to) * 0.5, r + (to - from).abs() * 0.5);
    match arc.plane {
        ArcPlane::Xy => None,
        ArcPlane::Xz => {
            let (y, r) = across(mv.from.y, mv.to.y);
            Some(Capsule { a: Point2::new(lo, y), b: Point2::new(hi, y), r })
        }
        ArcPlane::Yz => {
            let (x, r) = across(mv.from.x, mv.to.x);
            Some(Capsule { a: Point2::new(x, lo), b: Point2::new(x, hi), r })
        }
    }
}

/// The highest stock that the tool's disc of radius `r` can meet along
/// `path`, rapids included, on the grid the program ahead leaves.
pub(super) fn sweep_top(path: &Toolpath, r: f64, prior: &mut PriorCell) -> SweptTop {
    sweep_top_within(path, r, prior, MAX_CAPSULES)
}

fn sweep_top_within(path: &Toolpath, r: f64, prior: &mut PriorCell, max: usize) -> SweptTop {
    let mut capsules = Vec::with_capacity(path.moves.len().min(max));
    for mv in &path.moves {
        match chord_sweeps(mv, r, arc_turn(mv)) {
            Some(chords) => capsules.extend(chords),
            None => match upright_arc_sweep(mv, r) {
                Some(c) => capsules.push(c),
                None => return SweptTop::NoReading,
            },
        }
        if capsules.len() > max {
            return SweptTop::TooLong;
        }
    }
    prior.swept_top(&capsules)
}

#[cfg(test)]
#[path = "swept_read_tests.rs"]
mod tests;
