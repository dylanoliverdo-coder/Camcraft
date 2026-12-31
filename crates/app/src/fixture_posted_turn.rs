//! Whether the pose of an A table under a B head can be read for the steel that rides the part (#9934).
//! The letters of a path have B outside, and this table is outside of its head. So a pose or a turn that
//! uses the two is read by the joints of the solver ([`crate::pole_swing`]), about the exact X and Y. Where
//! the machine file does not permit that, the job is refused by name.
//!
//! The same for a record that leaves open whether a rotary of the A/B pair turns the part (#10211), and for
//! each other pair that the solver cannot read and that is not known to have B outside. While each move uses
//! one letter, the letters are right on each chain that such a record can be.
//!
//! A rotary that is held counts as not used only where the tool stands as it is read, and a line that leans out
//! of level is asked on each pose ([`crate::fixture_lean_line`]).
//!
//! Provenance: the product of rotations along a serial chain (J. J. Craig, "Introduction to Robotics",
//! ch. 2-3), through our own pose law and joint solver; no vendor source consulted.

use crate::cl::{Toolpath, axis_to_angles, tilt_chain::lattice_angle};
use crate::fixture_lean_line::{exact_or_unused, poses_read};
use crate::fixture_table_head::{along, leans, pair, poses, table_and_head, way_unknown};
use crate::machine::tilt_chain::{self, TiltNest, tilt_nest};
use crate::machine::{AxisLimits, Machine};
use crate::pole_swing::Swings;
use crate::posting::index_swing::{RotaryLine, rotary_line};
use crate::swing_pieces::{angle_about_x, short_about_x};
use crate::verify::{HeadTilt, TablePose, other_ways};

/// The steel that rides the part can be judged on each pose and each turn of `path`. `swings` has the
/// moves that turn on a way of their own, and `joints` says that the post writes the joints of the solver
/// ([`crate::pole_swing::JointsOf`]). A post that does not writes A alone.
///
/// # Errors
/// By name. A turn of one letter alone needs no such reading, and a line that no move uses is not read.
pub(crate) fn readable(m: &Machine, path: &Toolpath, swings: Option<&Swings>, joints: bool) -> Result<(), String> {
    let Some((a, b)) = pair(m).filter(|_| leans(path)) else { return Ok(()) };
    let has_pair = tilt_chain::JointTrack::new(m).has_pair();
    let open = left_open(a, b);
    if let Some(open) = &open {
        // A post that writes A alone takes the short way about X, and with a pair `swings` has that way.
        let unread = if joints { letters_part(path, true) || goes_another_way(a, b, path) } else { !has_pair && letters_part(path, false) };
        if unread {
            return Err(format!("a fixture that rides the part is not judged: {} {open} - load the machine again", m.model));
        }
    }
    let table = table_and_head(m).filter(|(tilt, _)| *tilt == HeadTilt::B).map(|(_, table)| table);
    let read = if open.is_some() {
        Ok(()) // the letters are right on each chain
    } else if has_pair {
        table.zip(swings).map_or(Ok(()), |(table, s)| lines_in_use(m, table, path, s, joints))
    } else if !(joints && b_outside(m)) && letters_part(path, joints) {
        let unstated = [a, b].into_iter().find(|r| r.axis.is_none());
        Err(unstated.map_or_else(|| "its A and B rotaries do not turn about X and Y".to_owned(), |r| format!("its {} rotary states no axis", r.name)))
    } else {
        Ok(())
    };
    read.and_then(|()| poses_read(m, path, joints)).map_err(|why| {
        let chain = table.map_or_else(String::new, |t| format!(" turns the table on {} and tilts the head", t.name));
        format!("a fixture that rides the part is not judged: {why} ({}{chain})", m.model)
    })
}

/// What the record does not say about the two rotaries: whether each one turns the part. None when it says
/// so for the two. A project saved before #804 can say nothing.
fn left_open(a: &AxisLimits, b: &AxisLimits) -> Option<String> {
    let one = |r: &AxisLimits| Some(format!("states for one rotary of its A/B pair whether it turns the part, and not for {}", r.name));
    match (a.turns_part, b.turns_part) {
        (Some(_), Some(_)) => None,
        (None, Some(_)) => one(a),
        (Some(_), None) => one(b),
        (None, None) => Some(format!("does not state whether its rotaries {} and {} turn the part", a.name, b.name)),
    }
}

/// A rotary that can be a table on an open record goes round the other way (#9929) on a turn of `path`. Each
/// move uses one letter here, so the program has the letters on each chain.
fn goes_another_way(a: &AxisLimits, b: &AxisLimits, path: &Toolpath) -> bool {
    let words = words(path);
    [a, b].into_iter().enumerate().any(|(k, r)| {
        let poses: Vec<_> = words.iter().map(|(w, _)| TablePose { table: w[k], head: w[1 - k] }).collect();
        r.turns_part != Some(false) && way_unknown(r) && !other_ways(&poses).is_empty()
    })
}

/// The record states a chain with B outside, as the letters have it. The lines do not decide which rotary
/// is outside, so the solver is asked with lines that it can read.
fn b_outside(m: &Machine) -> bool {
    let mut m = m.clone();
    for r in m.axes.iter_mut().filter(|r| r.rotary) {
        r.axis = Some(if r.name.trim().eq_ignore_ascii_case("A") { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
    }
    tilt_chain::of_machine(&m).pair.is_some_and(|(a, b)| tilt_nest(&a, &b) == TiltNest::Letters)
}

/// The solver takes a line that stands a little off X or Y, and `swings` turn about the exact one. So the
/// line of each rotary that one of them uses has to be exact.
fn lines_in_use(m: &Machine, table: &AxisLimits, path: &Toolpath, swings: &Swings, joints: bool) -> Result<(), String> {
    if !joints {
        // A alone, on the tool angle about X: a line along -X only changes the sign of the word.
        let along_x = matches!(rotary_line(table), RotaryLine::Horizontal(u) if u[0].abs() >= 1.0 - 1e-9);
        return if along_x { Ok(()) } else { Err("the line of its table rotary is not along X".to_owned()) };
    }
    let head = pair(m).map(|(_, head)| head);
    // A pose that the solver refuses hides the angles after it: each line then counts as used.
    let (mut turned, mut tilted) = (!along(table, 0), !head.is_some_and(|head| along(head, 1)));
    if let Ok(poses) = poses(m, HeadTilt::B, path) {
        let turns = || (0..swings.posted.path.moves.len()).filter_map(|at| swings.posted.source(at)).filter_map(|at| Some((poses.get(at.checked_sub(1)?)?, poses.get(at)?)));
        turned = turns().any(|(from, to)| !exact_or_unused(table, 0, false, (from.table, to.table)));
        tilted = turns().any(|(from, to)| !head.is_some_and(|head| exact_or_unused(head, 1, true, (from.head, to.head))));
    }
    if turned {
        return Err("the line of its table rotary is not along +X".to_owned());
    }
    if tilted {
        return Err("the line of its head rotary is not along +Y".to_owned());
    }
    Ok(())
}

/// With no pair the laws read the letters of `path`. True when the machine does not hold them:
///
/// - The post writes the letters as they come. With the two off zero, at an end of a move or from one end to
///   the other, A outside is a different pose (#10196 has the program itself).
/// - The post writes A alone, and A takes its own way about X, or a pose is off the YZ plane.
fn letters_part(path: &Toolpath, joints: bool) -> bool {
    let parts = words(path).windows(2).any(|w| {
        let off = |k: usize| w[0].0[k] != 0.0 || w[1].0[k] != 0.0;
        off(0) && off(1) && (joints || !(w[0].1 && w[1].1))
    });
    parts || (!joints && short_about_x(path).is_some())
}

/// The letters A and B at the start of `path` and at the end of each move, and if the axis there is in the
/// YZ plane.
fn words(path: &Toolpath) -> Vec<([f64; 2], bool)> {
    // An angle at the step of the program. One that is no number stays none, and is off zero.
    let word = |v: f64| if v.is_finite() { lattice_angle(v) } else { v };
    let pose = |axis: Option<[f64; 3]>| {
        let [a, b, _] = axis.map_or([0.0; 3], axis_to_angles);
        ([word(a), word(b)], axis.is_none_or(|axis| angle_about_x(axis).is_some()))
    };
    // The first move starts on its own pose, and no axis is the upright (`verify::midpose`).
    let mut held = pose(path.moves.first().and_then(|mv| mv.axis));
    let mut out = vec![held];
    for mv in &path.moves {
        if mv.axis.is_some() {
            held = pose(mv.axis);
        }
        out.push(held);
    }
    out
}

#[cfg(test)]
#[path = "fixture_posted_turn_tests.rs"]
mod tests;
