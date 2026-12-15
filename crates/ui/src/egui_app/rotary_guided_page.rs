//! The operation page: Rotary Guided's fields (#6463). The passes run
//! end to end along the rotation axis, steered by the picked guide
//! chains - the guides set the passes' direction and never bound the
//! area; the axial window does. The heights read as ball-centre radii
//! about the axis, like the Rotary Flow band's (`multiaxis_page.rs`,
//! which is at the 400-line law, so this kind has its own module).
//!
//! Provenance: our own UI over the operation parameter model
//! (`OpParams::RotaryGuided`, #6462); no vendor material or text.

use super::fields::*;

/// The axial window a freshly armed group seeds, in mm from the work
/// offset origin along the axis.
const WINDOW_SEED: [f64; 2] = [-10.0, 10.0];

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let OpParams::RotaryGuided {
        tolerance,
        stepover,
        clearance_z,
        retract_z,
        feed,
        plunge_feed,
        climb,
        lateral_shift,
        axial_window,
        lead_deg,
        lag_deg,
        max_tilt_deg: _,
        stated_axis,
    } = params
    else {
        return;
    };
    if tab == SEC_HEIGHTS {
        height_editor(ui, "Clearance radius", world, op_ctx.as_deref(), clearance_z, "rotary_guided.clearance");
        hint(ui, "a ball-center radius about the rotation axis: the program opens, links between passes and exits on that cylinder");
        group(ui, LEVELS, None, |ui| {
            retract_radius_hop(ui, world, op_ctx.as_deref(), retract_z, clearance_z, "rotary_guided.retract");
        });
    }
    if tab == SEC_PASSES {
        rotary_stated_axis_editor(ui, stated_axis);
        prop_row(ui, "Lateral shift", |ui| num(ui, u, lateral_shift));
        hint(ui, "the ball stands this far beside the axis along axis x radial (+ is the front, machine -Y, on an A axis about +X). Needs a stated axis; the heights stay the radial component");
        auto_opt(ui, "Stepover", "Auto", stepover, "scallop law", (24.0 * tolerance.max(1e-9)).sqrt(), |ui, s| {
            num(ui, u, s)
        });
        hint(ui, "Auto: from cusp height and tool by the scallop law. Stated: the largest distance between neighbouring passes' ball centres, at every station; the passes are spaced unevenly");
        prop_row(ui, "Cusp height", |ui| num(ui, u, tolerance));
        hint(ui, "surface finish: the highest ridge left between adjacent passes, by the scallop law");
        hint(ui, "the guides steer, they do not bound: the passes follow the picked guide chains' twist and cover the whole part along the axis (or the axial window), all the way round. Picks that share an end join into one guide; the Geometry tab names them Guide 1, Guide 2, ...");
        axial_window_editor(ui, u, axial_window);
        hint(ui, "the tool stands on the radial from the axis: no lead or lag on this kind yet");
        // A lead or lag stated by a project or MCP is refused at
        // generate; the rows show only then, so it can be set to 0 here.
        if *lead_deg != 0.0 || *lag_deg != 0.0 {
            prop_row(ui, "Tool lead angle", |ui| num_unit(ui, lead_deg, "°"));
            prop_row(ui, "Tool lag angle", |ui| num_unit(ui, lag_deg, "°"));
            hint(ui, "stated by the project and refused at generate: set both to 0");
        }
    }
    if tab == SEC_FEEDS {
        prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
        prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
        check_row(ui, "Climb milling", climb);
        hint(ui, "every pass cuts the same way along the axis and returns on a link, so climb or conventional holds pass after pass");
    }
}

/// The axial window: a group armed by its checkbox, then the two ends
/// in mm along the axis from the work offset origin. Off machines the
/// whole part along the axis.
fn axial_window_editor(ui: &mut Ui, u: Unit, w: &mut Option<[f64; 2]>) {
    let mut armed = w.is_some();
    let g = group(ui, "Axial window", Some(&mut armed), |ui| {
        if let Some(ends) = w.as_mut() {
            prop_row(ui, "From", |ui| num(ui, u, &mut ends[0]));
            prop_row(ui, "To", |ui| num(ui, u, &mut ends[1]));
        }
    });
    if g.toggled {
        *w = armed.then_some(WINDOW_SEED);
    }
    hint(ui, "along the axis from the work offset origin; From must come before To. Off: the whole part along the axis");
}
