//! The setup's Tool list page, laid out like the WCS page (#1440, after
//! #739): titled groups - the tools the setup uses, the time and travel
//! readout, the exports - with the readout as a real table instead of
//! space-padded text lines. Read-only by law: tools live in the Tool
//! Library and operations pick them (M3.2 stage C), so the only writes
//! here are the export dialogs and the row menu's Remove (`DeleteTool`), off
//! while an operation uses the tool; a row opens the tool library's editor.
//!
//! #5960: both tables are the SolidCraft kit's table (`table_custom`,
//! its heads, rows and cells).
//!
//! Provenance: the arithmetic is `camcraft_app::tool_list` (handbook
//! time = distance / rate); the layout is our own over the `layout` form
//! helpers and the SolidCraft kit's table; no vendor material.

use egui::{RichText, Ui};

use camcraft_app::tool_list::TOOL_CHANGE_S;
use camcraft_app::{model, op_time, tool_numbers};

use crate::state::{CommandKind, State};
use camcraft_app::units;

use solidcraft_ui_kit::{Button, Column, Item, Menu, Text, table_custom};

use super::kit_table::{Face, button_width, cell_width, revealed};
use super::layout::group;
use super::setup_home::says;

/// The title of a fold with a line of its own (`setup_home::says`).
pub(super) const TIMES: &str = "Time and travel";

/// The time and travel readout, and the exports.
pub(super) fn times_and_exports(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let _ = says::fold(ui, state, TIMES, true, |ui, state| readout(ui, state, ctx));
    // The export rows keep their own widgets: `browser_files::button`
    // (#1438) routes each through the browser build's refusal, which an
    // equal-width `even_row` cannot carry.
    group(ui, "Export", None, |ui| {
        super::setup_post_page::tool_list_export(ui, state, ctx);
        super::setup_post_page::sheet_report_export(ui, state, ctx);
        sheet_footer(ui, state);
    });
}

/// The setup-sheet export row (M3.2 stage D). Writing a sheet is a
/// read of the document plus a file write - like posting - so the
/// button queues the dialog arm and nothing touches the history.
fn sheet_footer(ui: &mut Ui, state: &mut State) {
    ui.horizontal(|ui| {
        if crate::browser_files::button(ui, state.browser_refusal_of(&CommandKind::SetupSheetDialog), "Export setup sheets…", "") {
            state.pending.push_back(CommandKind::SetupSheetDialog);
        }
        ui.label("(one page per setup, text)");
    });
}

/// The heads of the time and travel readout.
/// #6108: cut and rapid minutes apart, so air time is visible.
const READOUT_HEADS: [&str; 8] = ["Tool", "Ops", "Changes", "Cut", "Rapid", "Cut (min)", "Rapid (min)", "Est (min)"];
/// The heads of the tools table beside its diameter; the last column holds the
/// row's menu and shows no head (its name is for automation).
const TOOL_HEADS: [&str; 3] = ["T", "Tool", "Actions"];
/// A row's menu: the button, and its items.
const DOTS: &str = "\u{b7}\u{b7}\u{b7}";
pub(super) const EDIT: &str = "Edit\u{2026}";
pub(super) const REMOVE: &str = "Remove from the document";
const EDIT_ID: &str = "tool-edit";
const REMOVE_ID: &str = "tool-remove";

/// A fixed column as wide as its head and its widest cell.
fn fixed<'a>(ui: &Ui, head: &'a str, cells: &[String]) -> Column<'a> {
    let w = cell_width(ui, cells.iter().map(String::as_str), Face::Cell);
    Column::new(head, 0.0).min_content_width(w)
}

/// One cell's text in the kit's cell style.
fn text(ui: &mut Ui, value: &str) -> egui::Response {
    solidcraft_ui_kit::text(ui, value, Text::Cell)
}

/// What goes into the spindle here, in change order, with the shop's time
/// law behind the estimate (M3.2 stage C). #5960: the SolidCraft kit's
/// table, which scrolls sideways in a narrow pane.
fn readout(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let u = state.units();
    let rows = camcraft_app::tool_list::for_setup(&state.world, ctx);
    if rows.is_empty() {
        ui.label("Tool list: no generated operation in this setup yet.");
        return;
    }
    ui.label(
        // #6108: the note names the per-load allowance the tool row adds.
        RichText::new(format!("In change order. Cut and rapid are path lengths. A tool change adds {TOOL_CHANGE_S:.0} s."))
            .small()
            .weak(),
    );
    let mins = camcraft_app::setup_sheet::minutes;
    // (row key, cells): each tool, then its operations (#6108), then its
    // tool-change allowance, so the lines under a tool add up to it.
    let mut cells: Vec<(String, [String; 8])> = Vec::new();
    for row in &rows {
        let c = [
            row.tool.clone(),
            row.ops.len().to_string(),
            row.changes.to_string(),
            units::len(row.cut_mm, u, 2),
            units::len(row.rapid_mm, u, 2),
            mins(row.cut_min),
            mins(row.rapid_min),
            format_est_min(row.minutes, row.rotary_rate_missing),
        ];
        cells.push((format!("{} {}", c[0], c[7]), c));
        for op in &row.ops {
            let c = op_cells(state, op);
            cells.push((format!("{op} {}", c[7]), c));
        }
        let change = mins(row.changes as f64 * TOOL_CHANGE_S / 60.0);
        let c = ["  tool change(s)".to_owned(), String::new(), row.changes.to_string(), String::new(), String::new(), String::new(), String::new(), change];
        cells.push((format!("{} tool change(s) {}", row.tool, c[7]), c));
    }
    let columns: Vec<Column<'_>> = READOUT_HEADS
        .iter()
        .enumerate()
        .map(|(i, head)| {
            if i == 0 {
                Column::new(head, 2.0).flex().min_content_width(120.0)
            } else {
                fixed(ui, head, &cells.iter().filter_map(|(_, c)| c.get(i).cloned()).collect::<Vec<_>>())
            }
        })
        .collect();
    table_custom(ui, "tool_list_readout", &columns, "", |ui, table| {
        table.headers(ui, |_, _| false);
        for (key, c) in &cells {
            // The row reads as the tool (or the operation) and its time;
            // the tools table's row is the tool's name.
            let row = table.row(ui, key, false, |row| {
                for value in c {
                    row.cell(|ui| text(ui, value));
                }
            });
            if row.gained_focus() {
                table.reveal_row(row.rect);
            }
        }
    });
    let missing_rotary_rate = rows.iter().any(|r| r.rotary_rate_missing);
    ui.label(setup_total_text(
        camcraft_app::tool_list::setup_minutes(&state.world, ctx),
        missing_rotary_rate,
    ));
}

/// Format an `Est (min)` table cell, noting when a rotary axis has no
/// stated rate (#9207).
fn format_est_min(min: f64, rotary_rate_missing: bool) -> String {
    let base = camcraft_app::setup_sheet::minutes(min);
    if rotary_rate_missing {
        format!("{base} ({})", crate::operation_state::ROTARY_RATE_MISSING_TAG)
    } else {
        base
    }
}

/// Format the setup total line under the time-and-travel table (#9207).
pub(super) fn setup_total_text(minutes: f64, rotary_rate_missing: bool) -> String {
    let base = format!("Setup total: est {} min", camcraft_app::setup_sheet::minutes(minutes));
    if rotary_rate_missing {
        format!("{base} - {}", op_time::ROTARY_RATE_MISSING_NOTE)
    } else {
        base
    }
}

/// One operation's line under its tool (#6108): its travel and minutes
/// when current; "stale" for a cached path that is not current, "-" with
/// no path at all - never a 0 for a time that is not known.
pub(super) fn op_cells(state: &State, op: &str) -> [String; 8] {
    let w = &state.world;
    let e = model::find_by_name(w, op);
    let name = format!("  {op}");
    match e.as_ref().and_then(|e| op_time::estimate(w, e)) {
        Some(t) => {
            let mins = camcraft_app::setup_sheet::minutes;
            let u = state.units();
            [name, String::new(), String::new(), units::len(t.cut_mm, u, 2), units::len(t.rapid_mm, u, 2), mins(t.cut_s / 60.0), mins(t.rapid_s / 60.0), format_est_min(t.secs() / 60.0, t.rotary_rate_missing)]
        }
        None => {
            let word = if e.is_some_and(|e| op_time::cached(w, &e).is_some()) { "stale" } else { "-" };
            let dash = || "-".to_owned();
            [name, String::new(), String::new(), dash(), dash(), dash(), dash(), word.to_owned()]
        }
    }
}

/// The tools of the setup in one table that fits the narrowest Properties
/// pane (flow v2 slice 37): number, name, diameter and the row's menu. Tools
/// live in the document's library (decision #343 (b)), so the note says
/// plainly that an edit reaches every setup using the tool. A click on the
/// row, Enter and Edit open the tool in the tool library's editor; the setup
/// stays the subject of Properties.
pub(super) fn tool_table(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let used = table_rows(state, ctx);
    if used.is_empty() {
        ui.label("No operation in this setup uses a tool yet.");
        return;
    }
    let note = if used.iter().all(|(_, n)| *n == 0) {
        "No operation uses these tools yet: they are the job's tools, from the Tool library."
    } else {
        "Tools live in the document's tool library: editing one here edits it in every setup that uses it."
    };
    ui.label(RichText::new(note).small().weak());
    let u = state.units();
    let rows: Vec<[String; 3]> = used
        .iter()
        .map(|(tool, _)| {
            let number = tool_numbers::number_of(&state.world, tool).map_or_else(|| "?".to_owned(), |n| n.to_string());
            let d = model::find_by_name(&state.world, tool)
                .and_then(|e| model::tool_of(&state.world, &e))
                .map_or_else(|| "missing".to_owned(), |t| units::len(t.diameter, u, 3));
            [number, tool.clone(), d]
        })
        .collect();
    let of = |i: usize| rows.iter().filter_map(|r| r.get(i).cloned()).collect::<Vec<_>>();
    let diameter = format!("\u{d8} {}", u.suffix());
    let columns = [
        fixed(ui, TOOL_HEADS[0], &of(0)),
        Column::new(TOOL_HEADS[1], 2.0).flex().min_content_width(110.0),
        fixed(ui, &diameter, &of(2)),
        Column::new(TOOL_HEADS[2], 0.0).icon_only().min_content_width(button_width(ui, DOTS)),
    ];
    let mut open: Option<String> = None;
    let mut remove: Option<String> = None;
    table_custom(ui, "setup_tool_table", &columns, "", |ui, table| {
        table.headers(ui, |_, _| false);
        for [number, tool, d] in &rows {
            let mut reveal = false;
            let row = table.row(ui, tool, false, |row| {
                row.cell(|ui| text(ui, number));
                row.cell(|ui| {
                    super::tool_icons::named_glyph(ui, &state.world, tool);
                    text(ui, tool);
                });
                row.cell(|ui| text(ui, d));
                row.cell(|ui| match revealed_menu(ui, state, tool, &mut reveal) {
                    Some(Pick::Edit) => open = Some(tool.clone()),
                    Some(Pick::Remove) => remove = Some(tool.clone()),
                    None => {}
                });
            });
            if row.clicked() {
                open = Some(tool.clone());
            }
            if reveal || row.gained_focus() {
                table.reveal_row(row.rect);
            }
        }
    });
    if let Some(tool) = open {
        super::tool_library_dialog::leave::open_tool(state, &tool);
    }
    if let Some(tool) = remove {
        state.queue(CommandKind::DeleteTool(tool));
    }
}

/// What the user picked in a row's menu.
enum Pick {
    Edit,
    Remove,
}

/// The menu button of the row `tool`; it asks for its row when it takes the
/// keyboard.
fn revealed_menu(ui: &mut Ui, state: &State, tool: &str, reveal: &mut bool) -> Option<Pick> {
    let name = menu_name(tool);
    let r = revealed(ui, reveal, |ui| solidcraft_ui_kit::button(ui, DOTS, Button::Small)).on_hover_text(&name);
    r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name));
    if !r.clicked() && !Menu::response_is_open(&r) {
        return None;
    }
    let used = super::tool_library_dialog::help::users(state, tool).all;
    let why = (used > 0).then(|| if used == 1 { "1 operation of the job uses it".to_owned() } else { format!("{used} operations of the job use it") });
    let items = [
        Item::action(EDIT_ID, EDIT, ""),
        Item::sep(),
        Item { danger: true, ..Item::action(REMOVE_ID, REMOVE, "") }.off_because(why),
    ];
    match Menu::button_items(&r, &items)?.id.as_str() {
        EDIT_ID => Some(Pick::Edit),
        REMOVE_ID => Some(Pick::Remove),
        _ => None,
    }
}

/// The accessible name of a row's menu button.
#[must_use]
pub(super) fn menu_name(tool: &str) -> String {
    format!("Actions of {tool}")
}

/// The rows of the tools table, T1 first (the walk of 22 Dec): the tools
/// the setup's operations use, or, while none uses one, every tool of the
/// job with no operation (a tool added in the Tool library shows at once).
pub(super) fn table_rows(state: &State, ctx: Option<&str>) -> Vec<(String, usize)> {
    let mut rows = tools_of(state, ctx);
    if rows.is_empty() {
        // The one answer to "unused" (`tool_unused`): a suppressed operation has
        // its tool still (#8885), and so have an operation of another setup and a
        // table station.
        rows = camcraft_app::tool_unused::unused(&state.world).into_iter().map(|t| (t, 0)).collect();
    }
    let numbers = tool_numbers::numbers(&state.world).unwrap_or_default();
    let number = |t: &str| numbers.iter().find(|(n, _)| n == t).map_or(u32::MAX, |(_, n)| *n);
    rows.sort_by_key(|(t, _)| number(t));
    rows
}

/// (tool, operation count) for the setup's active operations, in program
/// order - the same walk as [`readout`] (#8885).
pub(super) fn tools_of(state: &State, ctx: Option<&str>) -> Vec<(String, usize)> {
    camcraft_app::tool_list::for_setup(&state.world, ctx)
        .into_iter()
        .map(|row| (row.tool, row.ops.len()))
        .collect()
}
