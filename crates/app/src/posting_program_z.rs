//! #6372: the Z a posted program reads for a world Z of one setup's toolpath.
//!
//! One copy of the law for display readers (the playback readout): the post
//! subtracts the setup's one WCS origin (`posting::wcs_context`, the very
//! origin of `PARAM OriginZ`), and a setup frame that only turns about Z
//! (square or yaw) leaves Z alone otherwise. Two frames are not carried by
//! this law, so the answer is `None` and the reader says so, never a
//! guessed number: a flipped Z (the post refuses it, `post::wcs_flip::Z_REASON`)
//! and a WCS tilted off machine Z or without a finite placement.
//! Provenance: our own reading of RS-274 / ISO 6983 work offsets
//! (translation only) and of our own post stream; no vendor material.

use flecs_ecs::prelude::World;

use crate::posting::{OffsetFrame, offset_frame};
use crate::{model, posting, setup, setup_wcs_flip};

/// The program Z of the world Z `world_z` in the setup context `setup`
/// (`None`: the active setup), or `None` when the law above does not carry
/// the setup's frame or the number is not finite.
#[must_use]
pub fn program_z(world: &World, setup: Option<&str>, world_z: f64) -> Option<f64> {
    if !world_z.is_finite() || setup_wcs_flip::of_setup(world, setup)[2] {
        return None;
    }
    let frame = setup::wcs_entity(world, setup).and_then(|e| model::transform_of(world, &e)).map(|loc| offset_frame(&loc));
    if matches!(frame, Some(OffsetFrame::Rotated { .. } | OffsetFrame::NonFinite)) {
        return None;
    }
    let (_, origin) = posting::wcs_context(world, setup);
    Some(world_z - origin[2]).filter(|z| z.is_finite())
}
