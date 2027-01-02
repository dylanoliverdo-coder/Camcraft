//! The rotary words that the posts write for an A-and-B pair, pose after
//! pose (#7667): the joints of [`Chain::solve`], with the held angles
//! stepped as `chainAngles` steps them in every post's prelude. The stream
//! states each pose once, and the post solves each pose that it states, an
//! upright one too; a section starts with nothing held.
//!
//! One source for a check that must read the posted motion: where B counts
//! on past 180 the words do, and where the post writes the pose letters,
//! with their jump from 180 to -180, the words jump too. That both are the
//! same is pinned on the posted text (`script_rotary::posted_words`).
//!
//! Provenance: a thin step over [`super::tilt_chain`]; no vendor material.

use super::tilt_chain::{Chain, TiltNest, tilt_nest};

impl Chain {
    /// The nest of the A-and-B pair; None on a machine without the pair.
    #[must_use]
    pub fn nest(&self) -> Option<TiltNest> {
        self.pair.as_ref().map(|(a, b)| tilt_nest(a, b))
    }
}

/// The words of one section, stepped in the order of its moves.
#[derive(Clone, Debug)]
pub struct PostedWords<'a> {
    chain: &'a Chain,
    held: Option<[f64; 2]>,
}

impl<'a> PostedWords<'a> {
    /// A section's start: nothing is held.
    #[must_use]
    pub fn new(chain: &'a Chain) -> Self {
        Self { chain, held: None }
    }

    /// The words [A, B] (deg) of the next move that states a pose, by its
    /// letters; `cut` when it is no rapid. None where the post writes none:
    /// it refuses a pose out of the chain's reach or travel, and a cut with
    /// no continuous branch.
    pub fn step(&mut self, letters: [f64; 3], cut: bool) -> Option<[f64; 2]> {
        let step = self.chain.solve(letters, self.held, cut).ok()?;
        self.held = step.held;
        (step.broken.is_none() && self.chain.travel_refusal(step.joints).is_none()).then_some([step.joints[0], step.joints[1]])
    }
}
