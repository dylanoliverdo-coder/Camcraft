//! The hold of a tool that waits for a repair: the one door that creation,
//! generation and the post read (`tool_gate`).
//!
//! Provenance: our own command-layer design; no vendor material
//! consulted.

use crate::tools::{Tool, ToolKind};

/// #4691, #8054: a project can retain an invalid dovetail, or a diameter off
/// its indexable body, for repair. It reads the law of tool edits: a repair clears it.
/// #9464: a tap from a table without a pitch column waits for its pitch.
pub(super) fn repair_hold(tool: &Tool) -> Option<String> {
    match tool.kind {
        ToolKind::Dovetail => tool.why_not_sane(),
        ToolKind::Tap if tool.pitch <= 0.0 => Some("its thread pitch is not set - set the pitch on the tool".into()),
        _ => tool.indexable_diameter_refusal(),
    }
}
