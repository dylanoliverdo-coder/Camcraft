//! #9636: the feeds of a face to size. A feed that somebody gave is stored. In the place
//! of each other one the operation stores the start value that it always had, 1200 and 300
//! mm/min, with the mark that nobody gave it: it runs at most what the tool gives for the
//! material of the stock, and a quarter of that to plunge (`open_feeds`).
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use flecs_ecs::prelude::World;

use super::{CommandError, FaceToSizeSpec};
use crate::open_feeds::{MOST, OpenFeeds, cap, capped, plunge_of};

/// The feeds of `spec` that nobody gave.
pub(super) fn open_of(spec: &FaceToSizeSpec) -> OpenFeeds {
    OpenFeeds { feed: spec.feed().is_none(), plunge_feed: spec.plunge_feed().is_none() }
}

/// The feeds to store.
fn stored(spec: &FaceToSizeSpec) -> (f64, f64) {
    (spec.feed().unwrap_or(MOST), spec.plunge_feed().unwrap_or_else(|| plunge_of(MOST)))
}

/// The cutting and the plunge feed (mm/min) that `spec` runs on the active setup.
/// `None`: a feed is missing, and the tool states none.
#[must_use]
pub fn face_to_size_feeds(world: &World, spec: &FaceToSizeSpec) -> Option<(f64, f64)> {
    let open = open_of(spec);
    if !open.any() {
        return Some(stored(spec));
    }
    let tool = crate::model::find_by_name(world, spec.tool()).and_then(|e| crate::model::tool_of(world, &e))?;
    let material = crate::stock_material::in_force(world, crate::setup::active(world).as_deref());
    Some(capped(stored(spec), open, Some(cap(&tool, material)?)))
}

/// The feeds to store, or the refusal of a tool that states none where one is missing.
pub(super) fn or_refuse(world: &World, spec: &FaceToSizeSpec) -> Result<(f64, f64), CommandError> {
    face_to_size_feeds(world, spec)
        .map(|_| stored(spec))
        .ok_or_else(|| CommandError::Needs(format!("face to size needs a feed and a plunge feed: the tool '{}' states no feed", spec.tool())))
}
