//! The Trace operation's seed: a planar trace (no edge-follow record)
//! carrying the shared heights and feeds. Split out of `kinds.rs`
//! (#6509 review, the 400-line law).
//!
//! Provenance: our own design notes (#6509); no vendor material
//! consulted.

use super::{Carried, OpParams};

pub(super) fn seed_trace(c: &Carried) -> OpParams {
    OpParams::Trace {
        clearance_z: c.clearance,
        retract_z: None,
        top_z: c.top,
        bottom_z: c.bottom,
        stepdown: c.stepdown,
        feed: c.feed,
        plunge_feed: c.plunge,
        climb: c.climb,
        tilt: c.tilt,
        picks: crate::path_picks::PathPicks::default(),
        edge: None,
    }
}
