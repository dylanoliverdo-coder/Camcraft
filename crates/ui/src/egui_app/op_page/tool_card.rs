//! The Tool group of the operation page: the tool with its number, its kind and its size, the door to the
//! library, the one spindle speed and the feed, in one order on each kind. Which values run for the material
//! stands right under them; then the coolant, "Advanced", and the rest of the cutting data in a part that folds.
//! Every edit is one of the page's draft; nothing in the block writes the tool.
//! Provenance: our own layout over the SolidCraft kit's rows; no vendor material.

use egui::Ui;

use camcraft_app::{model, tool_numbers, units};

use crate::state::State;

use super::super::params_page::{fields_at, params_fields};
use super::super::tool_library_dialog::recipes_fill;
use super::super::{feeds_page, layout};
use super::{advanced, header};
use super::table::{GroupId, Rows};

/// "T2 · flat end mill Ø10.000", "T3 · drill Ø25.000 · 118°": the tool of the draft. The number is the one
/// that a program of its setup posts, or it is left out.
pub(super) fn tool_words(state: &State, setup: Option<&str>) -> Option<String> {
    let name = &state.op_ui.tool;
    let tool = model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e))?;
    let number = tool_numbers::shown_in(&state.world, setup, name).map_or_else(String::new, |n| format!("T{n} \u{b7} "));
    let tip = if tool.tip_angle.is_finite() && tool.tip_angle > 0.0 { format!(" \u{b7} {:.0}\u{b0}", tool.tip_angle) } else { String::new() };
    // An insert stands still: its size is no diameter that cuts.
    let size = if recipes_fill::rotating(tool.kind) { format!(" \u{d8}{}", units::len(tool.diameter, state.units(), 3)) } else { String::new() };
    Some(format!("{number}{}{size}{tip}", tool.kind))
}

pub(super) fn tool(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    header::tool_row(ui, state, rows.live.is_some());
    if let Some(words) = tool_words(state, rows.setup) {
        layout::result(ui, &words);
    }
    if rows.live.is_none() {
        params_fields(ui, state, GroupId::Tool.section());
        return;
    }
    if state.op_ui.params.kind().info().mounts_tool() {
        layout::prop_row(ui, "", |ui| header::library_door(ui, state));
    }
    feeds_page::speed(ui, state, rows.target);
    let feeds = GroupId::Tool.section();
    fields_at(ui, state, feeds);
    // Where the speed and the feed come from, and what is wrong with them, stands right under them.
    layout::end_rows(ui);
    feeds_page::source(ui, state, rows.target);
    header::coolant_row(ui, state, rows.live);
    advanced::fold(ui, state, feeds, fields_at);
    layout::end_rows(ui);
    feeds_page::rest(ui, state, rows.target);
}
