//! #7015: the name drawn beside a work-offset triad. It is the offset
//! name of the post the owning setup posts with (`G54` on an ISO post,
//! `preset 1` on a Klartext post), read through the same call the
//! Browser, the status chip and the view cube caption use. A WCS no
//! setup owns gets a neutral word, never a guessed offset.
//!
//! Provenance: our own display rule; RS-274 / ISO 6983 work offset
//! selection, no vendor material consulted.

use camcraft_app::setup;
use flecs_ecs::prelude::World;

/// The neutral label of a WCS entity that no setup claims.
pub(crate) const NEUTRAL: &str = "WCS";

/// The label of the work-coordinate entity `entity_name`: the offset name
/// of the setup that owns it, or of the setup-free document's own offset.
#[must_use]
pub(crate) fn of_wcs(world: &World, entity_name: &str) -> String {
    let setups = setup::names(world);
    if setups.is_empty() {
        return if setup::wcs_entity_name(world, None) == entity_name {
            setup::wcs_name(world, None)
        } else {
            NEUTRAL.to_owned()
        };
    }
    setups
        .iter()
        .find(|s| setup::wcs_entity_name(world, Some(s)) == entity_name)
        .map_or_else(|| NEUTRAL.to_owned(), |s| setup::wcs_name(world, Some(s)))
}
