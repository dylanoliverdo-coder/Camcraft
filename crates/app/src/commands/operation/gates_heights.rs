//! Height, rotary-radial, and flat-area command gates (split from `commands/operation/gates.rs`).

use flecs_ecs::prelude::World;

use crate::commands::CommandError;
use crate::operation::{self, OpParams, SrcRef};

/// The heights door (M11.3 A), one call for every command that writes
/// params or a source: ordering on resolved values (an op that would cut
/// upward), then every From: Selection height resolving against the
/// op's own source - an empty or vanished selection refuses by name
/// here, never reaches a generator as a silent 0 - and a trochoidal
/// microlift that would feed above the clearance plane (#774).
pub(super) fn heights_gate(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Result<(), CommandError> {
    if let Some(why) = params.face_floor_stock_refusal() {
        return Err(CommandError::Invalid(why.into()));
    }
    if let Some(why) = operation::selection_heights_sane(world, setup, src, params) {
        return Err(CommandError::Invalid(why));
    }
    if let Some(why) = operation::floor_stock_depth_refusal(world, setup, Some(src), params) {
        return Err(CommandError::Invalid(why));
    }
    if !operation::depth_sane(world, setup, Some(src), params) {
        return Err(CommandError::Invalid(format!(
            "a {} operation must cut downward: its top height resolves below its bottom height (check the From references)",
            params.kind()
        )));
    }
    if let Some(why) = operation::microlift_sane(world, setup, Some(src), params) {
        return Err(CommandError::Invalid(why));
    }
    if let Some(why) = operation::contour_tab_refusal(world, setup, src, params) {
        return Err(CommandError::Invalid(why));
    }
    if let Some(why) = operation::contour_finish_work_refusal(world, setup, src, params) {
        return Err(CommandError::Invalid(why));
    }
    Ok(())
}

/// The rotary radial door (#2774): a clearance or retract radius that stands
/// inside the stock's or the part's own radius about the fitted axis is
/// refused when the parameters are made or edited, in the generator's own
/// words. Open for every other kind and for a rotary op that still uses the
/// Z planes; the generator's own law stays the backstop.
pub(super) fn rotary_radial_gate(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Result<(), CommandError> {
    match operation::radial_gate(world, setup, src, params) {
        Some(why) => Err(CommandError::Invalid(why)),
        None => Ok(()),
    }
}

/// The flat-area door: a pocket-family selection that collapses to a
/// line seen from above (a vertical wall's rim, a non-horizontal face)
/// is refused when it is picked or the kind is set, with the fix, not
/// only later at Generate - which keeps the same refusal as backstop.
pub(super) fn area_gate(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Result<(), CommandError> {
    match operation::selection_refusal(world, setup, src, params) {
        Some(why) => Err(CommandError::Invalid(why)),
        None => Ok(()),
    }
}
