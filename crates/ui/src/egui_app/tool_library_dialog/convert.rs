//! #4339: the "Convert to components" preview of the tool library window.
//! It stands in for the tool list while it is open. One row for each
//! standalone document tool: a tick, the tool, the proposed stack (holder,
//! collet, the tool as its cutting item) and the result - "same" (the
//! stack derives the same tool record and gauge length), "different" with
//! each difference, or "no match" with the reason. The "same" rows start
//! ticked; a "different" row converts only when the user ticks it; a "no
//! match" row cannot be ticked. "Convert selected" queues the ticked rows
//! as one undoable `ConvertToComponents`. The rows are the window's own
//! view state (`ConvertView`), computed on open and on Refresh only.
//! Provenance: our own page over our own command; no HSMWorks material
//! involved.

use egui::Ui;
use solidcraft_ui_kit::{Column, Text, table_custom};

use camcraft_app::tool_convert::Verdict;

use crate::egui_app::kit_table::{Face, cell_width};
use crate::egui_app::layout::{kit_button, kit_primary};
use crate::state::{ComponentAction, State};

/// The list header's button that opens the preview, and the page heading.
pub(crate) const OPEN: &str = "Convert to components…";
pub(crate) const HEADING: &str = "Convert to components";
/// The page's buttons.
pub(crate) const APPLY: &str = "Convert selected";
pub(crate) const SAME: &str = "Select the same rows";
pub(crate) const EVERY: &str = "Select every row that converts";
pub(crate) const REFRESH: &str = "Refresh";
pub(crate) const CLOSE: &str = "Close preview";
/// What a converted tool leaves behind: the library holder link.
pub(crate) const LINK_NOTE: &str = "A converted tool no longer uses its library holder: it leaves the holder's \"used by\" list, and a later change of the built-in holder reaches it only when you sync the holder component from the library.";
/// The tick of row `tool` (its AccessKit name).
#[must_use]
pub(crate) fn tick_label(tool: &str) -> String {
    format!("Convert {tool}")
}
const HEADS: [&str; 4] = ["", "Tool", "Proposed stack", "Result"];
const TABLE: &str = "tool_library_convert";

/// The kit table of the preview: a tick, the tool, the proposed stack and
/// the result word (its differences or reason are the word's hover text).
fn rows(ui: &mut Ui, view: &mut crate::state::ConvertView) {
    let words: Vec<&str> = view.rows.iter().map(|r| result_word(&r.verdict)).collect();
    let columns = [
        Column::new(HEADS[0], 0.0).icon_only().min_content_width(solidcraft_ui_kit::row_height()),
        Column::new(HEADS[1], 1.0).flex().min_content_width(100.0),
        Column::new(HEADS[2], 2.0).flex().min_content_width(160.0),
        Column::new(HEADS[3], 0.0).min_content_width(cell_width(ui, words.iter().copied().chain([HEADS[3]]), Face::Cell)),
    ];
    table_custom(ui, TABLE, &columns, "", |ui, table| {
        table.headers(ui, |_, _| false);
        for (row, picked) in view.rows.iter().zip(view.picked.iter_mut()) {
            let can = !matches!(row.verdict, Verdict::NoMatch(_));
            table.row(ui, &row.tool, false, |cells| {
                cells.cell(|ui| tick(ui, can, picked, &tick_label(&row.tool)));
                cells.cell(|ui| solidcraft_ui_kit::text(ui, &row.tool, Text::Cell));
                let stack = if row.names.is_empty() { "-".to_owned() } else { row.names.join(" > ") };
                cells.cell(|ui| solidcraft_ui_kit::text(ui, &stack, Text::Cell));
                cells.cell(|ui| {
                    let cell = solidcraft_ui_kit::text(ui, result_word(&row.verdict), Text::Cell);
                    if !matches!(row.verdict, Verdict::Same) {
                        cell.on_hover_text(result_text(&row.verdict));
                    }
                });
            });
        }
    });
}

/// The kit checkbox of a row, with no caption; `name` is its AccessKit
/// name, and it is greyed out (and cannot be ticked) while `can` is false.
fn tick(ui: &mut Ui, can: bool, picked: &mut bool, name: &str) {
    let r = ui.add_enabled_ui(can, |ui| solidcraft_ui_kit::checkbox(ui, "", picked)).inner;
    r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name.to_owned()));
}

/// What the page asks for after it is drawn.
enum Ask {
    Convert(Vec<String>),
    Same,
    Every,
    Refresh,
    Close,
}

pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let done = state.history.done_len();
    let Some(view) = state.tool_library.as_mut().and_then(|v| v.convert.as_mut()) else {
        return;
    };
    ui.strong(HEADING);
    ui.weak("Each standalone tool of the document with the component stack that gives it. The ticked rows convert in one undo step; a tool record never changes without your tick.");
    ui.weak(LINK_NOTE);
    // The reasons are hover texts (#6300): a preview is no issue of the
    // document. The page keeps a state word for the preview and each row.
    if let Some(e) = &view.error {
        ui.weak(NO_PREVIEW).on_hover_text(format!("No preview: {e}"));
    }
    if view.at != done {
        ui.weak("The document changed after this preview: Refresh before you convert.");
    }
    let mut ask = None;
    if view.rows.is_empty() && view.error.is_none() {
        ui.weak("The document has no standalone tool: each tool has a component stack.");
    } else {
        egui::ScrollArea::vertical().max_height((ui.available_height() - 40.0).max(120.0)).show(ui, |ui| rows(ui, view));
    }
    let selection = view.selection();
    ui.horizontal_wrapped(|ui| {
        let fresh = view.at == done;
        if kit_primary(ui, fresh && !selection.is_empty(), APPLY).on_hover_text("give each ticked tool its component stack: one undo step").clicked() {
            ask = Some(Ask::Convert(selection.clone()));
        }
        if kit_button(ui, true, false, SAME).on_hover_text("tick only the rows whose stack gives the same tool").clicked() {
            ask = Some(Ask::Same);
        }
        if kit_button(ui, true, false, EVERY).on_hover_text("tick the different rows too: read their differences first").clicked() {
            ask = Some(Ask::Every);
        }
        if kit_button(ui, true, false, REFRESH).on_hover_text("compute the preview again from the document").clicked() {
            ask = Some(Ask::Refresh);
        }
        if kit_button(ui, true, false, CLOSE).on_hover_text("back to the tool list; nothing changes").clicked() {
            ask = Some(Ask::Close);
        }
    });
    match ask {
        Some(Ask::Convert(tools)) => state.queue_component(ComponentAction::Convert { tools }),
        Some(Ask::Same) => {
            for (row, picked) in view.rows.iter().zip(view.picked.iter_mut()) {
                *picked = row.verdict == Verdict::Same;
            }
        }
        Some(Ask::Every) => {
            for (row, picked) in view.rows.iter().zip(view.picked.iter_mut()) {
                *picked = !matches!(row.verdict, Verdict::NoMatch(_));
            }
        }
        Some(Ask::Refresh) => state.open_convert(),
        Some(Ask::Close) => state.close_convert(),
        None => {}
    }
}

/// The state word of a preview that failed (#6300).
pub(crate) const NO_PREVIEW: &str = "No preview";

/// The result column: the verdict only; the differences or the reason are
/// the hover text of the word (#6300).
#[must_use]
pub(crate) fn result_word(v: &Verdict) -> &'static str {
    match v {
        Verdict::Same => "same",
        Verdict::Different(_) => "different",
        Verdict::NoMatch(_) => "no match",
    }
}

/// The result column: the verdict and its differences or reason.
#[must_use]
pub(crate) fn result_text(v: &Verdict) -> String {
    match v {
        Verdict::Same => "same".to_owned(),
        Verdict::Different(d) => format!("different: {}", d.join("; ")),
        Verdict::NoMatch(why) => format!("no match: {why}"),
    }
}
