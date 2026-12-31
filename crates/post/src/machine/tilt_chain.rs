//! The joint angles of a two-rotary tilt chain (#4417), as the post's
//! machine side reaches them: a thin facade over the shared solver
//! [`camcraft_cl::tilt_chain`], which sits next to the pose law it
//! solves for. The prelude's `chainAngles` (the host call in
//! `post::tilt_chain`), this machine check and the simulation's replay
//! (#4500) all call the same [`Chain::solve`] with the same held state,
//! so the check judges the joint solution that the post writes and the
//! replay turns it.
//!
//! Provenance: a thin facade over `cl::tilt_chain` (the product of
//! rotations along a serial chain, J. J. Craig, "Introduction to
//! Robotics", ch. 2-4, and our `cl::pose` law).

use super::Machine;
use crate::cl::{Move, MoveKind, Toolpath};

use crate::cl::tilt_chain::{chain_axis, letters_axis};
pub use crate::cl::tilt_chain::{CUT_TURN_MAX, Chain, Rotary, Step, TiltNest, tilt_nest};

/// The tilt pair of `m`, read from the rotaries that a post script
/// sees for it (`post::machine::mirror`, then `script_props`).
#[must_use]
pub fn of_machine(m: &Machine) -> Chain {
    let props = crate::post::machine::script_props(&crate::post::machine::mirror(m));
    props.get("rotaries").map(Chain::from_rotaries).unwrap_or_default()
}

/// #8085: `m` posts a turn of the part about X the short way round
/// ([`crate::cl::tilt_chain::posts_a_turn_short`] over the rotaries a
/// post script sees for it).
#[must_use]
pub fn posts_a_turn_short(m: &Machine) -> bool {
    let props = crate::post::machine::script_props(&crate::post::machine::mirror(m));
    props.get("rotaries").is_some_and(crate::cl::tilt_chain::posts_a_turn_short)
}

/// The joint angles [A, B, C] that the machine's rotaries hold for the
/// pose-law `letters` of a lone pose (no held angles): the first
/// solution inside the travel. A machine without an A and a B, and a pose
/// that turns at most one of the two, keep the letters. An A and a B that
/// are no pair refuse a turn that cannot be read (#10196).
///
/// # Errors
/// The refusal text, shared word for word with the post prelude.
pub fn joint_angles(m: &Machine, letters: [f64; 3]) -> Result<[f64; 3], String> {
    of_machine(m).solve(letters, None, false).map(|s| s.joints)
}

/// The held state of one toolpath, as the post keeps it for a section:
/// the joints of the last leaning move. The machine check steps it over
/// each move in order.
#[derive(Clone, Debug)]
pub struct JointTrack {
    chain: Chain,
    held: Option<[f64; 2]>,
}

impl JointTrack {
    #[must_use]
    pub fn new(m: &Machine) -> Self {
        Self { chain: of_machine(m), held: None }
    }

    #[must_use]
    pub fn has_pair(&self) -> bool {
        self.chain.has_pair()
    }

    /// The tool axis that the machine holds at the joints [A, B] (deg): by the
    /// product of the chain where A is the outer rotary, by the pose letters on
    /// each other nest. Between two solved poses the joints turn, so this gives
    /// the axis on the way (#9846).
    #[must_use]
    pub fn axis_at(&self, joints: [f64; 2]) -> [f64; 3] {
        if self.a_outer() { chain_axis(joints) } else { letters_axis(joints) }
    }

    /// The pair has A as its outer factor ([`Chain::a_outer`]): the post
    /// writes joint angles that are not the letters.
    #[must_use]
    pub fn a_outer(&self) -> bool {
        self.chain.a_outer()
    }

    /// #10157: the machine states the A and B pair and states no nest for it
    /// (the file does not say which rotary carries the other). The reading of
    /// such a pair follows the joints the program writes on both ways: the
    /// chain with A outside, and the letters (#10204 review).
    #[must_use]
    pub fn states_no_nest(&self) -> bool {
        self.chain.pair.as_ref().is_some_and(|(a, b)| tilt_nest(a, b) == TiltNest::Unstated)
    }

    /// The joint solution of a leaning move, the one the post writes.
    /// None for a move that states no lean: no axis, an upright axis, or
    /// a C-axis live-tool move. A rapid is not a cut.
    pub fn step(&mut self, mv: &Move) -> Option<Result<Step, String>> {
        if mv.rotary.is_some() {
            return None;
        }
        let axis = mv.axis.filter(|a| !crate::cl::is_vertical(a))?;
        let letters = crate::cl::axis_to_angles(axis);
        if self.chain.is_platter() {
            // #10196: the post of that trunnion solves it by itself. The
            // posts that write the solver's joints refuse the pose.
            return Some(Ok(Step { joints: letters, letters: true, held: self.held, broken: None }));
        }
        let step = self.chain.solve(letters, self.held, mv.kind != MoveKind::Rapid);
        if let Ok(s) = &step {
            self.held = s.held;
        }
        Some(step)
    }

    /// The joints of a move that states the upright axis. The post commands it too (A0 B0 in
    /// the stream) through the same solver, so a table that turns without end goes to the
    /// whole turn nearest to its held angle, and holds that one for the next lean (#9778).
    /// None for each other move.
    pub fn step_upright(&mut self, mv: &Move) -> Option<Result<Step, String>> {
        if mv.rotary.is_some() || !mv.axis.is_some_and(|a| crate::cl::is_vertical(&a)) {
            return None;
        }
        let step = self.chain.solve([0.0; 3], self.held, mv.kind != MoveKind::Rapid);
        if let Ok(s) = &step {
            self.held = s.held;
        }
        Some(step)
    }
}

/// The joint solution that [`JointTrack`] judges for each move of `path`
/// (None where a move states no lean).
#[must_use]
pub fn path_joints(m: &Machine, path: &Toolpath) -> Vec<Option<Result<Step, String>>> {
    let mut track = JointTrack::new(m);
    path.moves.iter().map(|mv| track.step(mv)).collect()
}
