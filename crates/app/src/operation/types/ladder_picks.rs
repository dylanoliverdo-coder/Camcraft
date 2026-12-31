//! The `picks` value of Face, Trace, Engrave and Trochoidal Slot (#2832):
//! the start and exit picks every cutting kind has, plus the depth
//! ladder's mode, which these four kinds have no `links` object to hold.
//!
//! Why here and not a field of its own: each literal of the four variants
//! already fills `picks` with `Default::default()`, so a new literal on
//! any branch builds with the remainder ladder and never names the mode
//! (`docs/decisions/2832-equal-steps-four-ops.md`). The mode is read only
//! through `OpParams::equal_steps`.
//!
//! Provenance: our own parameter model (#2012's equal-steps ladder); no
//! vendor material.

use crate::path_picks::PathPicks;

/// The start and exit picks of a kind with a depth ladder and no links,
/// and that ladder's mode. Derefs to the picks, so every pick reader
/// reads it as the `PathPicks` of any other kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LadderPicks {
    /// The user's start and exit picks (#1448).
    pub path: PathPicks,
    /// The equal-steps depth ladder (#2012, #2832): `false` (the default)
    /// is the remainder ladder every earlier file holds.
    pub equal_steps: bool,
}

impl From<PathPicks> for LadderPicks {
    fn from(path: PathPicks) -> Self {
        Self { path, equal_steps: false }
    }
}

impl std::ops::Deref for LadderPicks {
    type Target = PathPicks;
    fn deref(&self) -> &PathPicks {
        &self.path
    }
}

impl std::ops::DerefMut for LadderPicks {
    fn deref_mut(&mut self) -> &mut PathPicks {
        &mut self.path
    }
}
