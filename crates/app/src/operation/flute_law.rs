//! #3525 / #9285: a planar milling operation that cuts deeper below the
//! stock top than its tool's flute length is named by that cause, FIRST.
//! The law itself is `camcraft_sim::verify::flute_reach`; this file picks
//! the operations and places the finding. Provenance: the shop rule that
//! the depth of cut stays within the flute length (machine-tool handbooks);
//! our own reading.
//!
//! - Always a note, first in the notes, with the tool's name.
//! - A warning, first in the warnings, only when the shank and holder laws
//!   convicted the body on this path: then it explains the findings after
//!   it. Without them, the body passed beside every wall, and the note is
//!   the whole word (#3525 decision: the collision laws decide the post).
//! - Never a reason the post is held.

use crate::cl::Toolpath;
use crate::operation::OpParams;
use crate::tools::ToolGeom;
use crate::verify::{self, Warning};

/// The planar milling kinds whose cut descends below the stock top:
/// 2D milling (Face, Contour, Pocket, Adaptive2D, Offset2D, Circular,
/// Slot, TrochoidalSlot, Trace, Engrave), helical/circular Bore, 3D
/// milling (Pocket3D, Finish3D) and MultiAxisRough.
///
/// Drill (`drill_reach`) and V-Carve (`vcarve_op`) already refuse a cut
/// deeper than the flute at generation. Rotary operations measure heights
/// radially about the rotary axis and answer to their own rotary laws.
fn judged(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Face { .. }
            | OpParams::Contour { .. }
            | OpParams::Pocket { .. }
            | OpParams::Adaptive2D { .. }
            | OpParams::Offset2D { .. }
            | OpParams::Circular { .. }
            | OpParams::Slot { .. }
            | OpParams::TrochoidalSlot { .. }
            | OpParams::Trace { .. }
            | OpParams::Engrave { .. }
            | OpParams::Bore { .. }
            | OpParams::Pocket3D { .. }
            | OpParams::Finish3D { .. }
            | OpParams::MultiAxisRough { .. }
    )
}

/// The findings of the body above the flutes: the shank and holder laws.
fn body_hit(w: &Warning) -> bool {
    matches!(
        w,
        Warning::ShankHit { .. }
            | Warning::HolderHit { .. }
            | Warning::SweepHit { .. }
            | Warning::ShankEnclosure { .. }
    )
}

/// Put the flute-reach note first in the path's notes and, when the body
/// was convicted, its warning first in `warns`. Nothing for another kind,
/// or when the cut stays within the flute length.
pub(super) fn name_first(params: &OpParams, path: &mut Toolpath, warns: &mut Vec<Warning>, geom: &ToolGeom, tool_name: &str, stock_top_z: f64) {
    if !judged(params) {
        return;
    }
    let Some(w) = verify::flute_reach(path, geom, stock_top_z) else {
        return;
    };
    if let Some(note) = verify::flute_note(tool_name, &w) {
        path.notes.insert(0, note);
    }
    if warns.iter().any(body_hit) {
        warns.insert(0, w);
    }
}

#[cfg(test)]
mod tests {
    use super::body_hit;
    use crate::verify::Warning;

    /// #5645: a leaning shank whose cylinder could not be read is still a
    /// finding of the shank law, so the flute-reach warning explains it.
    #[test]
    fn a_shank_enclosure_is_a_body_finding() {
        assert!(body_hit(&Warning::ShankEnclosure {
            at: 0,
            part: true,
            over_mm: 1.5,
        }));
    }
}
