//! The rows of the groups that the table of the operation page names. A body
//! draws and queues; it holds no state of its own.
//!
//! Provenance: our own code; no vendor material.

use egui::Ui;

use crate::state::State;

use super::super::layout::{self, consequence_wide};
use super::super::op_tabs::has_section;
use super::super::params_page::params_fields;
use super::super::{boundary, engrave_text, feeds_page, geo_page, offset_pick_rows, sinker_pick_rows, start_exit_rows, turning_start_exit_rows};
use super::header;
use super::table::{GroupId, Rows};

pub(super) fn tool(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    header::tool_rows(ui, state, rows.live, rows.live.is_some());
    params_fields(ui, state, GroupId::Tool.section());
    // M13.2: material, edge, flutes and the suggestion.
    feeds_page::cutting_group(ui, state, rows.target);
}

pub(super) fn geometry(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    header::link_rows(ui, state, rows.target, rows.live);
    // A first note of the geometry is a line of its own, never help of "Setup".
    layout::end_rows(ui);
    engrave_text::text_group(ui, state, rows.target, rows.live);
    // The walk of 22 Dec: a hole kind machines its hole list, so the Holes
    // rows come first, and the model-pick rows (what a click selects, the
    // stock contour) show only while picks are stored, to remove them.
    let holes = crate::hole_pick::takes(&state.op_ui.params);
    if holes {
        params_fields(ui, state, GroupId::Geometry.section());
    }
    if !holes || state.op_ui.src_kind == 2 {
        crate::frame_cost::time("ui/properties.op.picks", || geo_page::pick_rows(ui, state, rows.target, rows.setup, rows.pal));
    }
    if let Some(note) = rows.live.and_then(|op| crate::height_memo::pocket_fit::advice(&state.world, rows.target, op)) {
        consequence_wide(ui, &note);
    }
    if !holes {
        params_fields(ui, state, GroupId::Geometry.section());
    }
    // The Boundary group (M11.5): how far the area reaches.
    crate::frame_cost::time("ui/properties.op.boundary", || boundary::boundary_group(ui, state));
    if !has_section(state.op_ui.params.kind(), GroupId::Leads.section()) {
        pick_groups(ui, state);
    }
}

pub(super) fn heights(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Heights.section());
}

pub(super) fn passes(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Passes.section());
}

pub(super) fn leads(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Leads.section());
    pick_groups(ui, state);
}

/// The start, exit and order rows of every kind (#3324 to #3333, O12): on
/// the Entry and exit group, or on Geometry for a kind without that group
/// (Face, Drill). The tab page draws them on the same tab.
pub(super) fn pick_groups(ui: &mut Ui, state: &mut State) {
    let kind = state.op_ui.params.kind();
    let u = state.units();
    sinker_pick_rows::sinker_pick_groups(ui, u, &mut state.op_ui.params);
    start_exit_rows::hole_order_groups(ui, u, &mut state.op_ui.params);
    start_exit_rows::closed_loop_groups(ui, u, &mut state.op_ui.params);
    offset_pick_rows::offset_groups(ui, u, &mut state.op_ui.params);
    offset_pick_rows::circular_groups(ui, u, &mut state.op_ui.params);
    offset_pick_rows::surface_groups(ui, u, &mut state.op_ui.params);
    start_exit_rows::not_taken_groups(ui, kind);
    turning_start_exit_rows::meridian_groups(ui, u, &mut state.op_ui.params);
}

pub(super) fn accuracy(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Accuracy.section());
}
