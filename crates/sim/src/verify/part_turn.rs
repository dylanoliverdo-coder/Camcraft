//! The tool against steel that rides the part, on a way round of the table
//! that is not the posted one (#9929). The part and its steel stand still
//! here and the tool goes round them: at the table angle `t` and the head
//! angle `h` the tool stands on `R(t) tool(h)`. The tip runs on its line, and
//! the two letters run linearly with it (the law of [`super::table_turn`]).
//!
//! A path states an axis, and the fixture laws turn the A and B letters of
//! that axis between two moves. Those letters do not say which way the table
//! goes. So the turn is cut into short pieces, each with the one axis of its
//! middle: a piece turns nothing, and no letter is read. The tool stands off
//! that axis by at most half the turn of the piece times the reach of the
//! tool, and [`PartTurn::pad`] is that distance.
//!
//! Provenance: rotation about a fixed line (J. J. Craig, "Introduction to
//! Robotics", ch. 2); a point at the distance `r` moves at most `r` times the
//! angle. Our own design; no vendor source consulted.

use super::arc_bulge::Bulge;
use super::table_turn::{HeadTilt, TablePose, axis_in_part};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

/// The most (mm) that the far end of the tool turns in one piece: the step
/// of the posed law (`midpose`).
const STEP: f64 = 0.5;
/// The most pieces of one chord of a move; past it the pad grows instead.
const MAX_PIECES: f64 = 4096.0;
/// The chord error (mm) of an arc.
const ARC_CHORD: f64 = 0.02;
/// Two turns (deg) that differ by more than this go different ways: they
/// differ by whole turns.
const SAME_TURN: f64 = 1.0;
/// The tool axis of the path and the one of the joints agree this closely
/// (the letters stand on a 0.001 deg lattice).
const AXIS_TOL: f64 = 1e-4;

/// The turns of a path that go another way round, in the frame of the part.
#[derive(Clone, Debug, Default)]
pub struct PartTurn {
    pub path: Toolpath,
    /// The most (mm) that the tool stands off its place in `path`.
    pub pad: f64,
    /// None for a move that only puts the tool on the axis of the next piece.
    source: Vec<Option<usize>>,
}

impl PartTurn {
    /// The move of the source path that move `at` is a piece of. None for a
    /// move that is no motion of the machine: a hit there means nothing.
    #[must_use]
    pub fn source(&self, at: usize) -> Option<usize> {
        self.source.get(at).copied().flatten()
    }
}

/// The moves of `path` whose table turn on `way` is not the one of `posted`.
/// Each list has the angles at the end of each move. `reach` is the farthest
/// distance (mm) of a point of the tool from its tip.
///
/// # Errors
/// By name: poses that do not belong to the path, a C turn, a number that is
/// not finite, or angles that do not hold the tool axis of a move.
pub fn part_turns(path: &Toolpath, posted: &[TablePose], way: &[TablePose], tilt: HeadTilt, reach: f64) -> Result<PartTurn, String> {
    if posted.len() != path.moves.len() || way.len() != path.moves.len() {
        return Err("the table angles do not belong to the path".to_owned());
    }
    if !(reach.is_finite() && reach >= 0.0) {
        return Err("the length of the tool is not finite".to_owned());
    }
    let mut out = PartTurn::default();
    let mut held = path.moves.first().and_then(|m| m.axis).unwrap_or([0.0, 0.0, 1.0]);
    for (i, m) in path.moves.iter().enumerate() {
        let before = held;
        held = m.axis.unwrap_or(held);
        let Some(prev) = i.checked_sub(1) else { continue };
        let (from, to) = (way[prev], way[i]);
        let (turn, tilts) = (to.table - from.table, to.head - from.head);
        // A NaN is not the same turn: it goes on to its refusal.
        if (turn - (posted[i].table - posted[prev].table)).abs() <= SAME_TURN {
            continue;
        }
        if m.rotary.is_some() {
            return Err(format!("move {i} turns C while the table and the head turn"));
        }
        if !(m.from.is_finite() && m.to.is_finite() && turn.is_finite() && tilts.is_finite()) {
            return Err(format!("move {i} has a number that is not finite"));
        }
        for (pose, axis) in [(from, before), (to, held)] {
            let a = axis_in_part(tilt, pose);
            let off = (a[0] - axis[0]).hypot(a[1] - axis[1]).hypot(a[2] - axis[2]);
            if off.is_nan() || off > AXIS_TOL {
                return Err(format!("the posted angles of move {i} do not hold its tool axis"));
            }
        }
        let chords = m.segments3(ARC_CHORD);
        let bulge = if m.arc.is_some() { Bulge::of(m, chords.len()).deviation() } else { 0.0 };
        let n = chords.len().max(1) as f64;
        // The axis turns by no more than the two letters together.
        let swung = (turn.abs() + tilts.abs()).to_radians() * reach / n;
        let pieces = (swung / STEP).ceil().clamp(1.0, MAX_PIECES);
        let pad = bulge + 0.5 * swung / pieces;
        if !pad.is_finite() {
            return Err(format!("the table turn of move {i} cannot be read"));
        }
        out.pad = out.pad.max(pad);
        for (k, &(p, q)) in chords.iter().enumerate() {
            let point = |s: f64| Point3::new(p.x + (q.x - p.x) * s, p.y + (q.y - p.y) * s, p.z + (q.z - p.z) * s);
            for j in 0..pieces as usize {
                let s = |j: f64| j / pieces;
                let middle = (k as f64 + s(j as f64 + 0.5)) / n;
                let axis = Some(axis_in_part(tilt, TablePose { table: from.table + turn * middle, head: from.head + tilts * middle }));
                let (a, b) = (point(s(j as f64)), point(s(j as f64 + 1.0)));
                out.path.moves.push(Move { axis, ..Move::new(MoveKind::Rapid, a, a, None) });
                out.source.push(None);
                out.path.moves.push(Move { axis, ..Move::new(m.kind, a, b, m.feed) });
                out.source.push(Some(i));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "part_turn_tests.rs"]
mod tests;
