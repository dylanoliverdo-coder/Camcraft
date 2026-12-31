//! The blocks behind a clip as the rapids at a copy read them (#9445): [`crate::rest::BehindClip`] in the frame of a path.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::rapid_copies::box_round;
use super::rapid_stack::share_a_point;
use crate::geometry::Triangle;

pub(super) struct ClippedBlocks {
    /// The solid of each block; none where the shape of one is not known, so no shift is proved to be on one block.
    proof: Option<Vec<Vec<Triangle>>>,
    /// The block where the stock starts, when the setup reads another size.
    start: Option<Vec<Triangle>>,
    /// A block cannot be read at all.
    unread: bool,
    /// How far that stock stands past its mesh.
    pub(super) error: f64,
    /// How much longer each shift can be meant than it is (#9402).
    stretch: f64,
}

impl ClippedBlocks {
    pub(super) const NONE: Self = Self { proof: Some(Vec::new()), start: None, unread: false, error: 0.0, stretch: 1.0 };

    pub(super) fn of(world: &World, behind: &crate::rest::BehindClip) -> Self {
        let mut out = Self { stretch: behind.stretch(), ..Self::NONE };
        let (blocks, start) = behind.solids(world);
        for (i, (setup, solid)) in blocks.into_iter().enumerate() {
            let known = super::contour_stock::allowance(world, Some(&setup)).filter(|_| solid.as_ref().is_some_and(|s| crate::verify::closed_solids(std::slice::from_ref(s))));
            // A mesh of unknown fidelity, or one that is no closed shell, bounds nothing: the box round it does.
            let solid = if known.is_some() { solid } else { solid.and_then(|s| box_round(&s)) };
            let Some(solid) = solid else { return Self { proof: None, start: None, unread: true, error: 0.0, ..out } };
            if start == Some(i) {
                (out.start, out.error) = (Some(solid.clone()), known.unwrap_or(0.0));
            }
            out.proof = out.proof.filter(|_| known.is_some()).map(|mut all| {
                all.push(solid);
                all
            });
        }
        out
    }

    /// The same in the frame of a 3+2 plane.
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        Self {
            proof: self.proof.as_ref().map(|all| all.iter().map(|s| frame.local_facets(s)).collect()),
            start: self.start.as_ref().map(|s| frame.local_facets(s)),
            ..*self
        }
    }

    /// Each block has a point in common with itself moved by `v`, also when each pitch in `v` was rounded down (#9402).
    pub(super) fn shared(&self, v: [f64; 3]) -> bool {
        self.proof.as_ref().is_some_and(|all| all.iter().all(|s| share_a_point(s, s, v, self.stretch)))
    }

    /// The place `at` is on the first block that stands, also where the setup declares a narrower one.
    pub(super) fn on_the_first(&self, at: [f64; 3]) -> bool {
        at.iter().all(|x| x.abs() < 1e-6) || self.shared(at)
    }

    /// The block that stands at a place with a block of its own, beside the one that the setup reads.
    ///
    /// # Errors
    /// It cannot be read.
    pub(super) fn standing(&self) -> Result<Option<&[Triangle]>, ()> {
        if self.unread { Err(()) } else { Ok(self.start.as_deref()) }
    }
}
