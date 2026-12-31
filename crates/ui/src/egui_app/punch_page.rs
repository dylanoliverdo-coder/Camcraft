//! The operation page: the Center Punch's fields (#4587) - the band of
//! circle diameters on Geometry, the two planes on Heights, the dwell
//! and the head on Feeds. Every value edits the page draft; Apply rides
//! the command history (EditOperationParams, undoable).
//!
//! Provenance: our own UI over our own parameters (public sheet-cutting
//! practice: marks at the centres of small circles, made before the
//! cuts); no vendor text.

use super::fields::*;
use camcraft_app::operation::{CenterPunchOp, MarkHead};

const HEADS: [&str; 2] = ["Torch (short timed fire)", "Marking head"];

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let OpParams::CenterPunch(p) = params else {
        return;
    };
    let CenterPunchOp { clearance_z, top_z, min_diameter, max_diameter, dwell, head } = p;
    if tab == SEC_GEO {
        prop_row(ui, "Minimum diameter", |ui| num(ui, u, min_diameter));
        prop_row(ui, "Maximum diameter", |ui| num(ui, u, max_diameter));
        if *min_diameter > *max_diameter {
            consequence(ui, "the minimum diameter is above the maximum: no circle is marked");
        } else {
            hint(ui, "each closed circle with a diameter in this band takes one mark at its centre; other contours are not marked");
        }
    }
    if tab == SEC_HEIGHTS {
        height_editor(ui, "Clearance (travel)", world, op_ctx.as_deref(), clearance_z, "punch.clearance");
        height_editor(ui, "Top of plate", world, op_ctx.as_deref(), top_z, "punch.top");
        hint(ui, "a mark stands on the plate top; nothing is cut");
    }
    if tab == SEC_FEEDS {
        prop_row(ui, "Dwell", |ui| num_unit(ui, dwell, "s"));
        let mut hi = usize::from(*head == MarkHead::Marker);
        prop_row(ui, "Mark with", |ui| combo(ui, "punch.head", &mut hi, &HEADS));
        *head = if hi == 1 { MarkHead::Marker } else { MarkHead::Torch };
        if !camcraft_app::cl::mark_dwell_ok(*dwell) {
            consequence(ui, "the dwell must be from 0.001 s to 60 s: a mark is a short fire");
        } else if *head == MarkHead::Marker {
            hint(ui, "the machine file states the marking head: its X and Y offset from the torch and its on and off codes");
        } else {
            hint(ui, "the torch fires at each centre for the dwell; put this operation before the cuts");
        }
    }
}
