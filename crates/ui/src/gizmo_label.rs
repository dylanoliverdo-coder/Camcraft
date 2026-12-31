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

/// The words of a work zero that nobody placed: the program then counts from
/// the model origin (owner, 21 Dec: the default, with a warning).
pub(crate) const NOT_PLACED: &str = "model origin (not placed)";

/// The work offset of a setup by its name, and [`NOT_PLACED`] while its zero
/// has no place: a name alone reads as a zero that somebody set. Words only: no
/// gate reads this.
pub(crate) fn offset_words(world: &World, ctx: Option<&str>) -> String {
    let name = setup::wcs_name(world, ctx);
    if setup::wcs_entity(world, ctx).is_some() { name } else { format!("{name} \u{b7} {NOT_PLACED}") }
}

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
