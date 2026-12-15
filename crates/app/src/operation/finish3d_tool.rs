//! The 3D Finish tool law by pattern (#1531): a ball cuts every pattern;
//! a flat end mill or bull-nose cuts the Waterline pattern only, at a
//! stated stepdown. Asked by the commands that make, re-tool, retype or
//! edit the operation, by the tool problem the tree and the post read,
//! and again by generation - a mismatch is refused by name, never cut.
//!
//! Provenance: Z-level finishing with flat and bull-nose cutters is
//! general machining practice, read against our own generators (only
//! the Waterline pattern plans with the cutter's own shape). No vendor
//! material consulted.

use flecs_ecs::prelude::World;

use crate::finishing3d::FinishPattern;
use crate::model;
use crate::tools::{Tool, ToolKind};

use super::OpParams;

/// Whether `kind` is a flat end mill or bull-nose: the tools 3D Finish
/// takes in its Waterline pattern only.
#[must_use]
pub fn is_shaped(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::EndMill | ToolKind::BullNose)
}

/// Why `tool` cannot cut a 3D Finish with this pattern. `None` when it
/// can. A missing stepdown is generation's to name: a new Waterline
/// states it after it is made.
#[must_use]
pub fn refusal(tool: &str, def: &Tool, pattern: FinishPattern) -> Option<String> {
    (is_shaped(def.kind) && pattern != FinishPattern::Waterline).then(|| {
        format!(
            "'{tool}' is a {}: the {pattern:?} pattern of 3D Finish cuts with a ball-nose - pick the Waterline pattern and state its stepdown, or use a ball-nose",
            def.kind
        )
    })
}

/// The command door: the pattern law for the tool the operation names.
/// Open for every other kind and for a name that is not a tool (the
/// tool door names that one).
#[must_use]
pub fn door(world: &World, params: &OpParams, tool: &str) -> Option<String> {
    let OpParams::Finish3D { pattern, .. } = params else {
        return None;
    };
    let def = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e))?;
    refusal(tool, &def, *pattern)
}

/// A NEW 3D Finish made with a flat end mill or bull-nose takes the
/// Waterline pattern, the one that cuts with it. Called where the op is
/// made from the seed with a known tool (the ribbon's quick-add, MCP
/// `add_operation` before its params patch); a pattern the caller
/// states afterwards still wins, and meets [`door`].
pub fn seed_finish3d_for_tool(params: &mut OpParams, kind: ToolKind) {
    if let OpParams::Finish3D { pattern, waterlines, .. } = params
        && is_shaped(kind)
    {
        *pattern = FinishPattern::Waterline;
        *waterlines = true;
    }
}
