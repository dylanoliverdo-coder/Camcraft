//! The slot floor law (#4741): which tool form a Slot's floor takes. A
//! flat floor takes a flat end mill or bull-nose; a round floor (a
//! stated floor radius) takes a ball end mill whose radius the floor can
//! hold. Asked by the command that makes or re-tools the operation, and
//! again by generation - a mismatch is refused by name, never cut.
//!
//! Provenance: machine-tool handbook practice (a radius groove is cut
//! with a ball end mill on its centre line) read against our own command
//! model; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::model;
use crate::tools::{Tool, ToolKind};

use super::OpParams;

/// Why `tool` cannot cut a Slot `width` wide with this floor. `None`
/// when it can. `width` is `None` while only the picks will state it:
/// then the radius is judged at generation, with the fitted width.
#[must_use]
pub fn refusal(tool: &str, def: &Tool, width: Option<f64>, floor_radius: f64) -> Option<String> {
    let ball = def.kind == ToolKind::BallNose;
    if floor_radius == 0.0 {
        return ball.then(|| {
            format!(
                "'{tool}' is a ball-nose and the slot has a flat floor: a ball leaves the floor corners uncut - state the slot's floor radius for a round-bottom slot, or use a flat end mill or bull-nose"
            )
        });
    }
    if !ball {
        return Some(format!(
            "'{tool}' is a {} and the slot has a round floor (floor radius {floor_radius:.3} mm): a round-bottom slot cuts with a ball-nose - use a ball end mill, or set the floor radius to 0 for a flat floor",
            def.kind
        ));
    }
    // A width no slot can have is the generator's and `is_sane`'s to name.
    let width = width.filter(|w| w.is_finite() && *w > 0.0)?;
    crate::machining2d::round_floor_refusal(width, def.diameter, floor_radius).map(|why| format!("'{tool}': {why}"))
}

/// The command door: the floor law for the tool the operation names.
/// Open for every other kind and for a name that is not a tool (the
/// tool door names that one). `width_stated` is false while the picks
/// still seed the width.
#[must_use]
pub fn door(world: &World, params: &OpParams, tool: &str, width_stated: bool) -> Option<String> {
    let OpParams::Slot { width, floor_radius, .. } = params else {
        return None;
    };
    let def = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e))?;
    refusal(tool, &def, width_stated.then_some(*width), *floor_radius)
}
