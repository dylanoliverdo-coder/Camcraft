//! The command door of the per-operation spindle speed override (#5172):
//! what an override must be, and which operations take none. Source: own
//! design note; RS-274 / ISO 6983 S word.

use flecs_ecs::prelude::World;

use crate::commands::CommandError;
use crate::model;
use crate::operation::OpParams;
use crate::schema::Operation;

fn synced(tool_name: &str) -> CommandError {
    CommandError::Invalid(format!("{} '{tool_name}'", crate::posting::SYNCED_FEED_REFUSAL))
}

/// An edit that keeps the override of `prev` and gives it `params` (a new
/// cycle, a new kind): refused when the feed of `params` is tied to the
/// tool's spindle speed, so no command leaves a tapping operation with an
/// override.
pub(super) fn kept_override_gate(world: &World, prev: &Operation, params: &OpParams) -> Result<(), CommandError> {
    if prev.spindle_rpm.is_none() {
        return Ok(());
    }
    let kind = model::find_by_name(world, &prev.tool).and_then(|e| model::tool_of(world, &e)).map(|t| t.kind);
    if crate::posting::feed_depends_on_spindle(params, kind) {
        return Err(CommandError::Invalid(format!(
            "{} '{}'; clear the operation's spindle speed first",
            crate::posting::SYNCED_FEED_REFUSAL,
            prev.tool
        )));
    }
    Ok(())
}

/// Validate a per-operation spindle speed override (#5172): finite, > 0,
/// on a spindle-turning operation/tool, not on an operation whose feed is
/// tied to the tool's spindle speed (a tapping cycle), and within the
/// tool's stated turning max_rpm when present.
pub(super) fn validate_spindle_rpm(
    world: &World,
    tool_name: &str,
    params: &OpParams,
    rpm: f64,
) -> Result<(), CommandError> {
    if !(rpm.is_finite() && rpm > 0.0) {
        return Err(CommandError::Invalid(format!(
            "spindle speed {rpm} rpm must be finite and over 0"
        )));
    }
    if !params.kind().info().mounts_tool() {
        return Err(CommandError::Invalid(format!(
            "a {} operation mounts no spindle tool and cannot override spindle speed",
            params.kind()
        )));
    }
    let Some(tool) = model::find_by_name(world, tool_name).and_then(|e| model::tool_of(world, &e)) else {
        // A tool that is not known: a stated tapping cycle is refused still.
        return if crate::posting::feed_depends_on_spindle(params, None) { Err(synced(tool_name)) } else { Ok(()) };
    };
    if !crate::posting::spins_spindle(tool.kind) {
        return Err(CommandError::Invalid(format!(
            "tool '{tool_name}' ({}) turns no spindle and cannot take a spindle speed override",
            tool.kind
        )));
    }
    if crate::posting::feed_depends_on_spindle(params, Some(tool.kind)) {
        return Err(synced(tool_name));
    }
    if let Some(max_rpm) = tool.turning.and_then(|t| t.max_rpm)
        && rpm > max_rpm
    {
        return Err(CommandError::Invalid(format!(
            "spindle speed {rpm} rpm is over tool '{tool_name}'s turning max rpm {max_rpm}"
        )));
    }
    Ok(())
}
