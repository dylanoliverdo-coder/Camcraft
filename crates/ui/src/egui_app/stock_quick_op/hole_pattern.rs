//! #4476: the Stock page's "Hole pattern" form - a Drill, Bore or Thread
//! operation on the stock from a point list, a line, a grid or a full or
//! partial bolt-hole circle, with an optional spot drill first. The fields
//! hold a draft; the button adds both operations in one undo step.
//!
//! Provenance: our own form over CamCraft's #3195 hole patterns and the
//! shared property rows; plain machining terms; no vendor material consulted.

use egui::Ui;

use camcraft_app::units::Unit;

use crate::state::State;

use super::super::fields::{combo, combo_owned, num_plain_valid, num_valid};
use super::super::layout::{CTRL_W, button_enabled, check_row, consequence, prop_row, text_row};
use super::hole_pattern_run::{self as run, HoleDraft, PatternDraft, SHAPES, SPACINGS};

pub(in crate::egui_app) const GROUP: &str = "Hole pattern";
const ADD: &str = "Add hole pattern";
const KINDS: [&str; 3] = ["Drill", "Bore", "Thread"];

/// The pattern's own rows; false when a number is refused.
fn pattern_fields(ui: &mut Ui, p: &mut PatternDraft, units: Unit) -> bool {
    let mut valid = true;
    let mut length = |ui: &mut Ui, label: &str, v: &mut f64| valid &= prop_row(ui, label, |ui| num_valid(ui, units, v));
    match p.shape {
        0 => {
            text_row(ui, "Points", &mut p.points, "hole_points", CTRL_W);
            super::super::layout::hint(ui, "x, y pairs separated by ';'");
        }
        1 | 2 => {
            length(ui, "Start X", &mut p.start[0]);
            length(ui, "Start Y", &mut p.start[1]);
            if p.shape == 1 {
                length(ui, "Pitch", &mut p.pitch);
                text_row(ui, "Count", &mut p.count, "hole_count", CTRL_W);
            } else {
                length(ui, "Pitch X", &mut p.pitch);
                length(ui, "Pitch Y", &mut p.pitch_y);
                text_row(ui, "Count X", &mut p.count, "hole_count", CTRL_W);
                text_row(ui, "Count Y", &mut p.count_y, "hole_count_y", CTRL_W);
            }
        }
        _ => {
            length(ui, "Centre X", &mut p.centre[0]);
            length(ui, "Centre Y", &mut p.centre[1]);
            length(ui, "Circle diameter", &mut p.circle_diameter);
            text_row(ui, "Count", &mut p.count, "hole_count", CTRL_W);
        }
    }
    let mut degrees = |ui: &mut Ui, label: &str, v: &mut f64| valid &= prop_row(ui, label, |ui| num_plain_valid(ui, v));
    match p.shape {
        1 | 2 => degrees(ui, "Angle (deg)", &mut p.angle),
        3 => {
            degrees(ui, "Start angle (deg)", &mut p.start_angle);
            prop_row(ui, "Spacing", |ui| combo(ui, "hole_spacing", &mut p.spacing, &SPACINGS));
            match p.spacing {
                1 => degrees(ui, "Angle between holes (deg)", &mut p.step),
                2 => degrees(ui, "Span (deg)", &mut p.span),
                _ => {}
            }
        }
        _ => {}
    }
    valid
}

/// A tool combo over the document's tools; the draft keeps the name.
fn tool_row(ui: &mut Ui, label: &str, id: &str, tools: &[String], chosen: &mut String) {
    let mut index = tools.iter().position(|name| name == chosen).unwrap_or(0);
    prop_row(ui, label, |ui| {
        ui.add_enabled_ui(!tools.is_empty(), |ui| combo_owned(ui, id, &mut index, tools));
    });
    if let Some(tool) = tools.get(index) {
        chosen.clone_from(tool);
    }
}

pub(in crate::egui_app) fn group_body(ui: &mut Ui, state: &mut State) {
    let _span = crate::frame_cost::span("ui/properties.stock.hole_pattern");
    ui.push_id(("stock_hole_pattern", state.history.identity()), |ui| {
        let units = state.units();
        let mut draft: HoleDraft = run::load(ui.ctx(), state);
        prop_row(ui, "Pattern", |ui| combo(ui, "hole_pattern_shape", &mut draft.pattern.shape, &SHAPES));
        let pattern_valid = ui.push_id(draft.pattern.shape, |ui| pattern_fields(ui, &mut draft.pattern, units)).inner;

        prop_row(ui, "Operation", |ui| combo(ui, "hole_pattern_kind", &mut draft.kind, &KINDS));
        let tools = state.tool_names();
        tool_row(ui, "Hole tool", "hole_pattern_tool", &tools, &mut draft.tool);
        let mut valid = pattern_valid;
        valid &= prop_row(ui, "Hole diameter", |ui| num_valid(ui, units, &mut draft.diameter));
        valid &= prop_row(ui, "Hole depth", |ui| num_valid(ui, units, &mut draft.depth));
        check_row(ui, "Through", &mut draft.through);
        check_row(ui, "Spot drill first", &mut draft.spot);
        if draft.spot {
            tool_row(ui, "Spot tool", "hole_pattern_spot_tool", &tools, &mut draft.spot_tool);
            valid &= prop_row(ui, "Spot depth", |ui| num_valid(ui, units, &mut draft.spot_depth));
        }

        let preview = draft.preview(units);
        consequence(ui, &preview.text);
        let points = preview.points.clone();
        let ready = !tools.is_empty() && valid && points.is_ok();
        let disabled_help = if tools.is_empty() {
            "Add a document tool on the Tools page first"
        } else {
            "Correct the pattern's numbers first"
        };
        let add = button_enabled(ui, ready, ADD)
            .on_hover_text("Add the operation on the stock, with the holes listed above, as one undo step")
            .on_disabled_hover_text(disabled_help);
        if add.clicked()
            && let Ok(points) = points
        {
            run::run(state, &draft, points);
        }
        run::store(ui.ctx(), state, draft);
    });
}
