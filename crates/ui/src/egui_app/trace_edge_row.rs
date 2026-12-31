//! The Trace page's edge-follow rows (#6509): on, the tool rides the
//! picked 3D model edges with a control point - a radius from the tool
//! axis and a height above the tip - on the stated side. Draft fields
//! only; Apply carries them through the operation's edit command. The
//! kept run is set through MCP (`edit_operation`) in this slice; the rows
//! show whether one is set.
//!
//! Provenance: our own widgets over the operation's edge-follow record;
//! no vendor material or text.

use super::super::fields::*;
use super::super::layout::prop_row_hint;
use camcraft_app::operation::{EdgeFollow, EdgeFollowSide};

const SIDES: [EdgeFollowSide; 5] =
    [EdgeFollowSide::On, EdgeFollowSide::Left, EdgeFollowSide::Right, EdgeFollowSide::Outside, EdgeFollowSide::Inside];
const SIDE_NAMES: [&str; 5] = ["On the edge", "Left (open edge)", "Right (open edge)", "Outside (closed loop)", "Inside (closed loop)"];

/// The edge-follow group of a Trace's Geometry tab.
pub(super) fn show(ui: &mut Ui, u: Unit, edge: &mut Option<EdgeFollow>) {
    // The group's own header checkbox switches the edge follow on and off.
    let mut on = edge.is_some();
    group(ui, "Edge follow (3D)", Some(&mut on), |ui| {
        let Some(e) = edge.as_mut() else {
            return;
        };
        prop_row_hint(ui, "Control point radius", "the control point's distance from the tool axis", |ui| num(ui, u, &mut e.radial));
        prop_row_hint(ui, "Control point height", "the control point's height above the tool tip: the tip rides this far under the edge", |ui| {
            num(ui, u, &mut e.depth)
        });
        let mut idx = SIDES.iter().position(|s| *s == e.side).unwrap_or(0);
        prop_row_hint(ui, "Side", "which side of the edge the tool axis stands on", |ui| combo(ui, "trace_edge_side", &mut idx, &SIDE_NAMES));
        if let Some(s) = SIDES.get(idx) {
            e.side = *s;
        }
        let kept = if e.keep.is_some() { "a kept run is set (edit it with MCP edit_operation)" } else { "the whole picked edge" };
        prop_row(ui, "Cuts", |ui| ui.label(kept));
    });
    if on != edge.is_some() {
        *edge = on.then(EdgeFollow::default);
    }
}
