//! The path as the machine runs it when one rotary turns the table and
//! one tilts the head (#9778). The posted table angle turns the part, a
//! fixture that stands still does not turn, and the tool leans by the
//! head angle alone. The path is written in the frame of the part, so
//! each tip is carried through the table angle of its own move, and the
//! tool stands on the head's axis there. Steel that stands still is then
//! read against that path with the ordinary fixture laws.
//!
//! Between two poses both letters run linearly and the tip runs on its
//! line in the frame of the part (the law of [`super::posed_steel`]), so
//! a table turn inside a move draws a curve in the machine. The curve is
//! cut into chords; [`MachinePath::pad`] is the most that the true tip
//! stands off its chord at the same fraction, and the caller grows the
//! steel by it. With `p(s) = R(t(s)) (p0 + s d)` the second derivative is
//! at most `rho T^2 + 2 |d| T` (`T` the turn, `rho` the farthest distance
//! from the line), and a chord stands off its curve by at most an eighth
//! of that.
//!
//! A control that wraps the table at a whole turn can take the other way
//! round to the same pose. [`other_ways`] gives the poses of those ways.
//!
//! Provenance: rotation about a fixed line and the interpolation error of
//! a chord are textbook (J. J. Craig, "Introduction to Robotics", ch. 2;
//! any numerical analysis text); rotary letters are RS-274 / ISO 841. Our
//! own design; no vendor source consulted.

use super::arc_bulge::Bulge;
use super::posed_steel::{off_axis, turn_about};
use super::rotary::RotaryAxis;
use crate::cl::{Move, Toolpath};
use crate::geometry::Point3;

/// The chord error (mm) that the cut of a table turn aims at.
const TURN_CHORD: f64 = 0.02;
/// The most pieces of one chord of a move; past it the pad grows instead.
const MAX_PIECES: f64 = 4096.0;
/// The tool axis of the path and the one of the joints agree this closely
/// (the letters stand on a 0.001 deg lattice, 1.7e-5 rad).
const AXIS_TOL: f64 = 1e-4;
/// A table turn (deg) from here on has a way round that is as short or
/// shorter. The slack is under the 0.001 deg lattice of the letters.
const HALF_TURN: f64 = 180.0 - 1e-6;

/// The two posted angles (deg) that a move ends on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TablePose {
    pub table: f64,
    pub head: f64,
}

/// Which letter tilts the head; the other one turns the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadTilt {
    /// An A head (about X) over a B table (about Y).
    A,
    /// A B head (about Y) over an A table (about X).
    B,
}

impl HeadTilt {
    /// The direction of the table's line.
    fn table_dir(self) -> [f64; 3] {
        match self {
            HeadTilt::A => [0.0, 1.0, 0.0],
            HeadTilt::B => [1.0, 0.0, 0.0],
        }
    }

    /// The tool axis in the machine at the head angle `deg`.
    fn tool(self, deg: f64) -> [f64; 3] {
        let (s, c) = deg.to_radians().sin_cos();
        match self {
            HeadTilt::A => [0.0, -s, c],
            HeadTilt::B => [s, 0.0, c],
        }
    }
}

/// A path in the machine frame.
#[derive(Clone, Debug)]
pub struct MachinePath {
    pub path: Toolpath,
    /// For each move of `path`, the index of its move in the source.
    pub source: Vec<usize>,
    /// The most (mm) that the true tip stands off `path`.
    pub pad: f64,
}

/// The other ways that a control which wraps the table can run `poses`
/// (#9841): for each turn of a half turn or more, the short way round and
/// the way against it. Each result has the poses of `poses`, their table
/// angles off by whole turns, so each move ends on its own pose. A way that
/// is `poses` itself is left out; empty when no turn is that long.
#[must_use]
pub fn other_ways(poses: &[TablePose]) -> Vec<Vec<TablePose>> {
    let way = |against: bool| {
        let mut before = poses.first().map_or(0.0, |p| p.table);
        let mut at = before;
        let mut other = false;
        let run: Vec<_> = poses
            .iter()
            .map(|p| {
                let turn = p.table - before;
                before = p.table;
                let mut taken = turn;
                if turn.abs() >= HALF_TURN {
                    let up = turn.rem_euclid(360.0);
                    let short = if up <= 180.0 { up } else { up - 360.0 };
                    // A whole turn stands still the short way: against it is the turn back.
                    let lead = if short.abs() < 1e-6 { turn } else { short };
                    taken = if against { short - 360.0 * lead.signum() } else { short };
                    other |= (taken - turn).abs() > 1.0;
                }
                at += taken;
                TablePose { table: at, head: p.head }
            })
            .collect();
        other.then_some(run)
    };
    [false, true].into_iter().filter_map(way).collect()
}

/// `path` as the machine runs it: `poses` has the angles at the end of
/// each move, and the table turns about the line through `pivot` (path
/// frame, table at zero). The first move starts on its own pose.
///
/// # Errors
/// By name: poses that do not belong to the path, a C turn, a number that
/// is not finite, or angles that do not hold the tool axis of a move.
pub fn machine_path(path: &Toolpath, poses: &[TablePose], tilt: HeadTilt, pivot: Point3) -> Result<MachinePath, String> {
    if poses.len() != path.moves.len() {
        return Err("the table angles do not belong to the path".to_owned());
    }
    let line = RotaryAxis { origin: pivot, dir: tilt.table_dir() };
    // The letter turns the tool right-handed against the part (ISO 841),
    // so the table turns the part the other way.
    let carry = |p: Point3, deg: f64| if deg == 0.0 { p } else { turn_about(&line, p, -deg.to_radians()) };
    let mut out = MachinePath { path: Toolpath::new(Vec::new()), source: Vec::new(), pad: 0.0 };
    let mut from = poses.first().copied().unwrap_or(TablePose { table: 0.0, head: 0.0 });
    let mut held = [0.0, 0.0, 1.0];
    for (i, (m, &to)) in path.moves.iter().zip(poses).enumerate() {
        if m.rotary.is_some() {
            return Err(format!("move {i} turns C while the table and the head turn"));
        }
        if !(m.from.is_finite() && m.to.is_finite() && to.table.is_finite() && to.head.is_finite()) {
            return Err(format!("move {i} has a number that is not finite"));
        }
        held = m.axis.unwrap_or(held);
        let tip = turn_about(&RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: line.dir }, Point3::new(held[0], held[1], held[2]), -to.table.to_radians());
        let tool = tilt.tool(to.head);
        let off = (tip.x - tool[0]).hypot(tip.y - tool[1]).hypot(tip.z - tool[2]);
        if off.is_nan() || off > AXIS_TOL {
            return Err(format!("the posted angles of move {i} do not hold its tool axis"));
        }
        if from.table == 0.0 && to.table == 0.0 {
            // The part stands as written, and the head alone leans the tool. The
            // move takes the axis of the head: along Y each B gives one axis,
            // and the letters of the path can say a B that the table is not at.
            out.path.moves.push(Move { axis: m.axis.map(|_| tool), ..*m });
            out.source.push(i);
        } else {
            let chords = m.segments3(TURN_CHORD);
            let bulge = if m.arc.is_some() { Bulge::of(m, chords.len()).deviation() } else { 0.0 };
            let n = chords.len().max(1) as f64;
            let turn = (to.table - from.table).to_radians().abs() / n;
            for (k, &(p, q)) in chords.iter().enumerate() {
                let rho = off_axis(&line, p).max(off_axis(&line, q));
                let d = Point3::new(q.x - p.x, q.y - p.y, q.z - p.z);
                let bend = (rho * turn * turn + 2.0 * d.x.hypot(d.y).hypot(d.z) * turn) / 8.0;
                let pieces = (bend / TURN_CHORD).sqrt().ceil().clamp(1.0, MAX_PIECES);
                let pad = bulge + bend / (pieces * pieces);
                if !pad.is_finite() {
                    return Err(format!("the table turn of move {i} cannot be read"));
                }
                out.pad = out.pad.max(pad);
                // The point and the angles at fraction `s` of this chord.
                let at = |s: f64| {
                    let t = (k as f64 + s) / n;
                    let table = from.table + (to.table - from.table) * t;
                    let point = Point3::new(p.x + d.x * s, p.y + d.y * s, p.z + d.z * s);
                    (carry(point, table), tilt.tool(from.head + (to.head - from.head) * t))
                };
                let mut last = at(0.0).0;
                for j in 1..=pieces as usize {
                    let (point, axis) = at(j as f64 / pieces);
                    out.path.moves.push(Move { axis: Some(axis), ..Move::new(m.kind, last, point, m.feed) });
                    out.source.push(i);
                    last = point;
                }
            }
        }
        from = to;
    }
    Ok(out)
}

/// The axis of the tool in the frame of the part, at the angles `at`.
pub(super) fn axis_in_part(tilt: HeadTilt, at: TablePose) -> [f64; 3] {
    let [x, y, z] = tilt.tool(at.head);
    let line = RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: tilt.table_dir() };
    let a = turn_about(&line, Point3::new(x, y, z), at.table.to_radians());
    [a.x, a.y, a.z]
}

#[cfg(test)]
#[path = "table_turn_tests.rs"]
mod tests;
