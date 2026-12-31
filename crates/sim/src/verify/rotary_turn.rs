//! The rapid turn that a machine makes through its joint angles (#9876).
//!
//! [`super::rotary::rotary_hits`] lerps the letters of the pose law, B the
//! outer factor. On a chain where A is the outer factor, the post writes
//! the joint angles of the chain instead, and keeps A in (-180, 180]. Two
//! poses that are a few degrees apart can then have the joints A 178 and
//! A -178: the control turns A back through 356 degrees. The letters see
//! the short turn and find nothing. Here the same field is replayed (the
//! cuts carve it on their letters, as that law does) and each rapid is
//! read on the joints of its two ends, each joint on its own straight
//! line, as the control runs them.
//!
//! The law stops at the first rapid that strikes. It judges no cut: the
//! solver itself refuses a cut whose joints jump (`Step::broken`).
//!
//! Provenance: the product of rotations along a serial chain (J. J.
//! Craig, "Introduction to Robotics", ch. 2-3) as
//! [`crate::cl::tilt_chain`] states it, over the field of
//! [`super::rotary_field`] (sources cited there). Our own design.

use crate::cl::tilt_chain::chain_axis;
use crate::cl::{axis_to_angles, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::probe::Cutter;
use super::rotary::{dist, lerp, pose, RotaryAxis, RotaryLaw, GRID_PATH, MAX_SAMPLES};
use super::rotary_field::Field;
use super::RoundBar;

/// The largest turn between two samples, degrees (the letters' law too).
const TURN_STEP: f64 = 2.0;
/// Tool axes closer than this are one axis, degrees: ten times the
/// rounding of the words, and under 0.02 mm at 100 mm from the tip.
const SAME_AXIS: f64 = 0.01;

/// The joints [A, B] at the start of a move and at its end, degrees.
type Span = ([f64; 2], [f64; 2]);

/// A rapid whose turn through the joints enters the work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RapidTurn {
    /// The move, as an index into the path.
    pub at: usize,
    /// The joints [A, B] it starts from, degrees.
    pub from: [f64; 2],
    /// The joints [A, B] it ends on, degrees.
    pub to: [f64; 2],
    /// The part itself is struck, not only the stock.
    pub part: bool,
}

/// The span of each move. `joints[i]` is the pose that move `i` states,
/// or None where it states none and the rotaries stay. Before the first
/// stated pose nothing is known, so no turn is invented for the first
/// move, as in the letters' law.
fn spans(joints: &[Option<[f64; 2]>]) -> Vec<Option<Span>> {
    let mut held: Option<[f64; 2]> = None;
    joints
        .iter()
        .map(|j| {
            let to = j.or(held)?;
            let from = held.unwrap_or(to);
            held = Some(to);
            Some((from, to))
        })
        .collect()
}

fn swing(from: [f64; 2], to: [f64; 2], s: f64) -> [f64; 3] {
    chain_axis([from[0] + (to[0] - from[0]) * s, from[1] + (to[1] - from[1]) * s])
}

fn turn(from: [f64; 2], to: [f64; 2]) -> f64 {
    (to[0] - from[0]).abs().max((to[1] - from[1]).abs())
}

fn steps(deg: f64) -> usize {
    ((deg / TURN_STEP).ceil() as usize).clamp(1, MAX_SAMPLES)
}

/// The rapids whose tool axis on the joints leaves the axis on the
/// letters: the ones that the letters' law did not judge.
fn off_the_letters(path: &Toolpath, spans: &[Option<Span>]) -> Vec<bool> {
    let mut held = path.moves.first().and_then(|m| m.axis).map_or([0.0; 3], axis_to_angles);
    path.moves
        .iter()
        .zip(spans)
        .map(|(m, span)| {
            let (a, b) = (held, m.axis.map_or(held, axis_to_angles));
            held = b;
            let Some((from, to)) = span.filter(|_| m.kind == MoveKind::Rapid) else { return false };
            let n = steps(turn(from, to).max(turn([a[0], a[1]], [b[0], b[1]])));
            (0..=n).any(|k| {
                let s = k as f64 / n as f64;
                let (u, v) = (swing(from, to, s), pose(a, b, s));
                let d = ((u[0] - v[0]).powi(2) + (u[1] - v[1]).powi(2) + (u[2] - v[2]).powi(2)).sqrt().to_degrees();
                // A value that is no number is no agreement.
                d.is_nan() || d > SAME_AXIS
            })
        })
        .collect()
}

/// Whether some rapid of `path` turns the tool through axes that its
/// letters do not show: the cheap door before a field is built.
#[must_use]
pub fn turns_off_the_letters(path: &Toolpath, joints: &[Option<[f64; 2]>]) -> bool {
    joints.len() != path.moves.len() || off_the_letters(path, &spans(joints)).contains(&true)
}

/// The first rapid that strikes the work on the turn of its joints, or
/// `Ok(None)` when each one is clear. `round` is the bar that a declared round
/// `stock` is the mesh of: it is read in place of the mesh (#9852).
///
/// # Errors
/// The path cannot be judged (a degenerate axis, field, tool or list of
/// joints): the caller refuses, never passes.
pub fn rapid_turn_hit(
    path: &Toolpath,
    joints: &[Option<[f64; 2]>],
    ax: &RotaryAxis,
    (stock, round): (Option<&[Triangle]>, Option<RoundBar>),
    part: &[Triangle],
    cutter: &Cutter,
    law: &RotaryLaw,
) -> Result<Option<RapidTurn>, &'static str> {
    if joints.len() != path.moves.len() || joints.iter().flatten().flatten().any(|v| !v.is_finite()) {
        return Err("the joint angles of its moves are not known");
    }
    let atoms = cutter.atoms();
    if atoms.is_empty() || !(law.step.is_finite() && law.step > 0.0) {
        return Err("its tool has no shape to judge");
    }
    let mut f = Field::build(ax, stock, round, part, law.cell).ok_or("the work about its axis cannot be read")?;
    let spans = spans(joints);
    let judged = off_the_letters(path, &spans);
    let (fl, pilot) = (cutter.flute_len, cutter.pilot_band());
    let mut at = path.moves.first().map_or(Point3::ZERO, |m| m.from);
    let mut held = path.moves.first().and_then(|m| m.axis).map_or([0.0; 3], axis_to_angles);
    for (i, m) in path.moves.iter().enumerate() {
        if !(m.from.is_finite() && m.to.is_finite()) {
            continue; // the NonFinite law owns it
        }
        let from = if i == 0 { m.from } else { at };
        let to_pose = m.axis.map_or(held, axis_to_angles);
        let along = ((dist(from, m.to) / law.step).ceil() as usize).min(MAX_SAMPLES);
        if m.kind != MoveKind::Rapid {
            // The carve of the letters' law, sample for sample.
            let n = along.max(steps(turn([held[0], held[1]], [to_pose[0], to_pose[1]])));
            for k in usize::from(i != 0)..=n {
                let s = k as f64 / n as f64;
                f.carve(&atoms, lerp(from, m.to, s), pose(held, to_pose, s), fl, pilot);
            }
        } else if let Some((a, b)) = spans[i].filter(|_| judged[i]) {
            // The two arrive together, then the turn ahead of the travel
            // or behind it, at each step of the turn.
            let turns = steps(turn(a, b));
            let n = along.max(turns);
            let together = (0..=n).map(|k| k as f64 / n as f64).map(|s| (s, s));
            let apart = GRID_PATH.iter().flat_map(|&s| (0..=turns).map(move |k| (s, k as f64 / turns as f64)));
            let mut struck: Option<bool> = None;
            for (s, t) in together.chain(apart) {
                if let Some(h) = f.check(&atoms, lerp(from, m.to, s), swing(a, b, t), 0.0, pilot, law.rapid_allow) {
                    struck = Some(struck.unwrap_or(false) || h.part);
                    if h.part {
                        break;
                    }
                }
            }
            if let Some(part) = struck {
                return Ok(Some(RapidTurn { at: i, from: a, to: b, part }));
            }
        }
        at = m.to;
        held = to_pose;
    }
    Ok(None)
}

#[cfg(test)]
#[path = "rotary_turn_tests.rs"]
mod tests;
