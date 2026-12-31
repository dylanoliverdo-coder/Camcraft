//! The cached result of generating an operation ([`Toolpath`]), a
//! component of [`super`], moved here whole for the 400-line rule when
//! it took the pose signature (#7511).
//!
//! Provenance: our own domain model; no vendor material.

use flecs_ecs::prelude::*;

use crate::cl::Toolpath as ClPath;
use crate::verify::Warning;

/// The cached result of generating an operation: the path plus the
/// warnings `verify` attached to it. Deleting the operation entity frees
/// both through the Rust-owned drop hooks (AGENTS.md resource invariant).
/// `sig` is the path's [`crate::path_sig::of`], computed once in
/// [`Toolpath::new`], the only way to build one (the field is private),
/// so the program-ahead digest reads it per frame without a clone
/// (#109 review B1). The cache is written whole, never edited in place.
/// `pose` is [`crate::path_sig::poses`], kept the same way: the reading
/// of Rotary Flow's stepdown (#7511) also depends on the tool's pose.
/// `lowest` is [`lowest_upright`], for a stamp that asks how deep the path goes (#9809).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Toolpath {
    pub path: ClPath,
    pub warnings: Vec<Warning>,
    sig: u64,
    pose: u64,
    lowest: f64,
}

/// The lowest tip of a path with an upright tool on a part that does not turn. No number is proved for another path, for an arc that can go
/// under its ends and for a height that is no number: `-inf`. `+inf` for a path with no moves.
fn lowest_upright(path: &ClPath) -> f64 {
    let tip = |m: &crate::cl::Move| {
        let upright = m.axis.is_none() && m.rotary.is_none() && m.arc.is_none_or(|arc| arc.plane.is_xy());
        if upright && m.from.is_finite() && m.to.is_finite() { m.from.z.min(m.to.z) } else { f64::NEG_INFINITY }
    };
    path.moves.iter().map(tip).fold(f64::INFINITY, f64::min)
}

impl Toolpath {
    #[must_use]
    pub fn new(path: ClPath, warnings: Vec<Warning>) -> Self {
        let sig = crate::path_sig::of(&path.moves);
        let pose = crate::path_sig::poses(&path.moves);
        let lowest = lowest_upright(&path);
        Self { path, warnings, sig, pose, lowest }
    }

    /// The same signatures over no moves: for a twin in which nobody reads a move
    /// (`document_copy::twin::of_the_holds`).
    #[must_use]
    pub(crate) fn without_its_moves(&self) -> Self {
        Self { path: ClPath::default(), warnings: Vec::new(), sig: self.sig, pose: self.pose, lowest: self.lowest }
    }

    /// The stored signature of `path` (see the type's doc).
    #[must_use]
    pub fn path_sig(&self) -> u64 {
        self.sig
    }

    /// The stored signature of the poses of `path`: each move's tool axis
    /// and C angle, which [`Self::path_sig`] does not hold.
    #[must_use]
    pub fn pose_sig(&self) -> u64 {
        self.pose
    }

    /// The stored [`lowest_upright`] of `path`.
    #[must_use]
    pub(crate) fn lowest_upright(&self) -> f64 {
        self.lowest
    }
}

impl Default for Toolpath {
    fn default() -> Self {
        Self::new(ClPath::default(), Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::Point3;

    #[test]
    fn only_an_upright_path_has_a_lowest_tip() {
        let down = |z: f64| Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 20.0), Point3::new(0.0, 0.0, z), Some(1.0));
        let of = |moves: Vec<Move>| Toolpath::new(ClPath::new(moves), Vec::new());
        assert_eq!(of(vec![down(5.0), down(3.0), down(8.0)]).lowest_upright(), 3.0);
        assert_eq!(of(vec![down(3.0)]).without_its_moves().lowest_upright(), 3.0, "the twin has it too");
        assert_eq!(of(Vec::new()).lowest_upright(), f64::INFINITY);
        let posed = Move { axis: Some([0.0, 0.6, 0.8]), ..down(5.0) };
        assert_eq!(of(vec![down(5.0), posed]).lowest_upright(), f64::NEG_INFINITY);
        assert_eq!(of(vec![down(5.0), down(f64::NAN)]).lowest_upright(), f64::NEG_INFINITY);
    }
}
