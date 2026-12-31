//! The Threading op's pitch-fit advice (#6383): an edit-time statement that
//! the insert is as wide as the pitch or wider, so Generate will refuse it.
//! Provenance: our own design notes; the predicate is the threading kernel's
//! own (`camcraft_motion::turning::insert_fits_pitch`, handbook single-point
//! threading); no vendor material.

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::schema::Operation;
use crate::tools::{Tool, ToolKind};
use crate::{model, turning};

/// Whether `tool` is a threading insert that does not fit a groove of
/// `pitch`, by the one predicate Generate asks. `false` for each other
/// kind of tool, and for a pitch, tolerance or width that Generate refuses
/// by an earlier door (not finite, not positive): this door says only its
/// own reason.
#[must_use]
pub fn thread_insert_too_wide(tool: &Tool, pitch: f64, tolerance: f64) -> bool {
    tool.kind == ToolKind::Thread
        && [tool.width, pitch, tolerance].iter().all(|v| v.is_finite())
        && tool.width > 0.0
        && pitch > 0.0
        && tolerance >= 0.0
        && !turning::insert_fits_pitch(tool.width, pitch, tolerance)
}

/// The Generate refusal for the Threading op `op_name`, read from its
/// committed tool and numbers with no model and no toolpath. `None` when the
/// insert fits, for each other kind, and when the tool is not a threading
/// insert (the tool law says that one).
#[must_use]
pub fn thread_fit_advice(world: &World, op_name: &str, op: &Operation) -> Option<String> {
    let OpParams::Threading { pitch, tolerance, .. } = &op.params else {
        return None;
    };
    let tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e))?;
    thread_insert_too_wide(&tool, *pitch, *tolerance).then(|| {
        format!("{op_name}: {}; Generate refuses it - choose a narrower threading insert", turning::insert_pitch_refusal(tool.width, *pitch))
    })
}
