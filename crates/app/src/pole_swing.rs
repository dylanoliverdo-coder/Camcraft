//! The turns that a machine makes on a different way than the path states
//! (#9840, #9846). A path states a pose as an axis, and the laws turn the A and
//! B letters of that axis. The joints that the post writes can turn on a
//! different way:
//!
//! - At A 90 and A -90 each B gives the same axis. A table that turns without
//!   end keeps the B that it held. A chain with A outside goes to A 90 B 0, or
//!   to A -90 B 180 where the travel of A permits no other.
//! - At B 90 and B -90 a chain with A outside keeps the A that it held, and
//!   the travel of A can turn a lean to its other solution (A 45 B 0 is
//!   A -135 B 180).
//! - The same chain turns its joints evenly, and the letters of a lean with an A
//!   and a B do not turn evenly then. The two ways part between the ends (#9954).
//! - A pair with no stated nest (the machine file does not say which rotary
//!   carries the other) has two ways between two poses with different letters.
//!   Both ways are read: the chain with A outside, and the letters (#10157).
//! - B 180 and B -180 are one pose. The table takes the near one.
//! - A lone A table has no B ([`crate::swing_pieces`], #9863).
//! - A post that does not write the joints of the solver (Haas, Tormach) writes
//!   A alone, also on a machine that has a B. A takes the short way about X then
//!   and counts on through 180, as on a lone A table.
//!
//! This module gives each such turn in short pieces along the joints, so that
//! a law that reads a path reads the real way.
//!
//! Provenance: RS-274 rotary letters and the singular pose of a two-rotary
//! chain (J. J. Craig, "Introduction to Robotics", ch. 2-4), through our own
//! joint solver; no vendor source consulted.

use std::collections::BTreeSet;

use flecs_ecs::prelude::World;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::cl::tilt_chain::{chain_axis, letters_axis};
use crate::machine::{Machine, tilt_chain};
use crate::post::dialect::solves_joints;
use crate::swing_pieces::{self, Pieces, UP, differs};

/// The turns that the machine makes on a different way than the path states.
#[derive(Clone, Debug, Default)]
pub(crate) struct Swings {
    /// As the machine turns its joints.
    pub posted: Pieces,
    /// The same moves as the path states them, for a comparison.
    pub stated: Pieces,
}

/// Whether the post that writes the program of a declared setup writes the
/// joints of the solver (`post::dialect::solves_joints`).
pub(crate) type JointsOf<'a> = dyn Fn(Option<&str>) -> bool + 'a;

/// [`JointsOf`] for the post that a declared setup mounts. A post that cannot
/// be read is refused by its own name; here it takes the reading by the joints.
pub(crate) fn mounted(world: &World, declared: Option<&str>) -> bool {
    crate::posting::script_of(&crate::setup_mount::post_of(world, declared)).map_or(true, |(_, text)| solves_joints(&text))
}

/// The turns of `path` that machine `m` makes on a different way than the
/// letters of the path do. None when there is none. `joints` says that the post
/// writes the joints of the solver. A pose that the solver refuses gives no
/// turn: the post refuses it by name. A pair with no stated nest is read on
/// both ways: the chain with A outside, and the letters (#10157).
pub(crate) fn of(m: &Machine, path: &Toolpath, joints: bool) -> Option<Swings> {
    if !path.moves.iter().any(|mv| mv.axis.is_some()) {
        return None;
    }
    let track = tilt_chain::JointTrack::new(m);
    let posted = match (track.has_pair(), joints) {
        (true, true) => by_joints(track, path),
        (true, false) => swing_pieces::short_about_x(path),
        (false, _) => swing_pieces::about_x(m, path),
    }?;
    let stated = as_stated(path, &posted);
    Some(Swings { posted, stated })
}

/// [`of`] on a machine with an A and a B, by the joint solver of the post. A cut
/// with no continuous branch is read too: the post refuses it by name, and this
/// says what else is on its way. Where the machine states no nest (#10157),
/// both ways are read on the joints the program writes: the chain with A
/// outside, and the letters.
fn by_joints(track: tilt_chain::JointTrack, path: &Toolpath) -> Option<Pieces> {
    let mut out = Pieces::default();
    let both_ways = track.states_no_nest();
    read_turns(track, path, &mut out, both_ways);
    (!out.path.moves.is_empty()).then_some(out)
}

/// The turns of `path` on one track, into `out`. One solve per move keeps the
/// joints the program writes: on a pair with no stated nest the solver keeps
/// the letters as they come (#10157). `both_ways` reads the axis on the way
/// twice on those fixed joints, with the chain and with the letters: the two
/// ways of a pair with no stated nest (#10204 review). A stated nest reads
/// one way, as [`tilt_chain::JointTrack::axis_at`] names it.
fn read_turns(mut track: tilt_chain::JointTrack, path: &Toolpath, out: &mut Pieces, both_ways: bool) {
    // The first move starts on its own pose (`verify::midpose`).
    let mut held: Option<([f64; 3], Option<[f64; 2]>)> = None;
    for (i, mv) in path.moves.iter().enumerate() {
        let solved = track.step(mv).or_else(|| track.step_upright(mv));
        let (from_axis, from) = held.unwrap_or((UP, Some([0.0; 2])));
        let to_axis = mv.axis.unwrap_or(from_axis);
        let to = match solved {
            Some(step) => step.ok().map(|s| [s.joints[0], s.joints[1]]),
            None if mv.axis.is_some() => None,
            None => from,
        };
        let first = held.replace((to_axis, to)).is_none();
        let (Some(from), Some(to)) = (from, to) else { continue };
        if first || !(mv.from.is_finite() && mv.to.is_finite()) {
            continue;
        }
        if from == to {
            continue; // no turn
        }
        let turn = [to[0] - from[0], to[1] - from[1]];
        let at = |s: f64| [0, 1].map(|k| from[k] + turn[k] * s);
        let mut poles = [-270.0, -90.0, 90.0, 270.0].map(|p| (p - from[0]) / turn[0]);
        poles.sort_by(f64::total_cmp);
        let deg = turn[0].abs().max(turn[1].abs());
        let mut read = |way: &dyn Fn([f64; 2]) -> [f64; 3]| {
            let axis = |s: f64| way(at(s));
            if differs(&axis, from_axis, to_axis, f64::INFINITY) {
                out.turn((i, mv), deg, &axis, &poles);
            }
        };
        if both_ways {
            read(&chain_axis);
            read(&letters_axis);
        } else {
            read(&|j| track.axis_at(j));
        }
    }
}

/// The moves that `posted` has pieces of, whole and as `path` states them.
fn as_stated(path: &Toolpath, posted: &Pieces) -> Pieces {
    let read: BTreeSet<usize> = (0..posted.path.moves.len()).filter_map(|at| posted.source(at)).collect();
    let mut out = Pieces::default();
    let mut held = path.moves.first().and_then(|mv| mv.axis).unwrap_or(UP);
    for (i, mv) in path.moves.iter().enumerate() {
        if read.contains(&i) {
            out.push(Move { axis: Some(held), ..Move::new(MoveKind::Rapid, mv.from, mv.from, None) }, None);
            out.push(*mv, Some(i));
        }
        held = mv.axis.unwrap_or(held);
    }
    out
}

#[cfg(test)]
#[path = "pole_swing_tests.rs"]
pub(crate) mod tests;
