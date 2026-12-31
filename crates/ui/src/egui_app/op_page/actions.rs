//! The operation page's fixed footer (flow slice 19), the same on every page:
//! Close, Apply and Generate, with the line that says what is not applied.
//! Rename, Clear toolpath, Discard edits and Delete are in the page's menu.
//!
//! Provenance: our own port of the M-c operation page (no vendor
//! material, strings or layouts consulted).

use egui::Ui;

use camcraft_app::model;
use camcraft_app::operation;
use camcraft_app::schema::Operation;

use crate::shortcut_keys::chord;
use crate::start_exit_pick;
use crate::state::{CommandKind, ErrorScope, State};

use super::super::colorvision::text_inks;
use super::super::layout::{kit_button, kit_primary};
use super::REFUSAL_LINK_HINT;
use crate::operation_state::{OperationState, Word};

/// The tallest the refusal line grows before it scrolls.
const REFUSAL_MAX_H: f32 = 64.0;

/// The operation's refusal line: a link that frames its spot when it
/// names one (#261 part 2; view state, like every camera move - no
/// command), else plain error text.
fn refusal_line(ui: &mut Ui, state: &mut State, msg: &str, ink: egui::Color32) {
    match state.refusal_focus() {
        Some(p) => {
            let text = egui::RichText::new(msg).color(ink).underline();
            let r = super::super::error_text::error_rich(ui, text, msg, true);
            if r.on_hover_text(REFUSAL_LINK_HINT).clicked() {
                crate::actions::frame_at(state, p);
            }
        }
        None => {
            super::super::error_text::error_text(ui, ink, msg);
        }
    }
}

/// The fixed footer (design v1 2.6, D4): the one refusal line, the line that
/// says what is not applied and what the next Esc does, and Close, Apply and
/// Generate in the kit's order, the primary one at the right edge.
pub(super) fn actions(ui: &mut Ui, state: &mut State, target: &str, live: Option<&Operation>) {
    refusal(ui, state, target);
    let edited = state.has_page_edits();
    // Apply never reads as a dead button: the hint says why it is dark,
    // or which edited field the door will refuse (crate::feedback).
    // #6300: a refusal ahead is a state word; the reason is an Issues row.
    let params = live.map(|o| &o.params);
    let ahead = edited && crate::feedback::apply_refusal(params, &state.op_ui.params).is_some();
    if ahead && state.error_for(ErrorScope::Operation).is_none() {
        // Enabled, but the door will refuse: a safety line, not help.
        ui.colored_label(text_inks(ui, &state.session_prefs).warn, crate::feedback::APPLY_REFUSED);
    }
    inspection(ui, state, target, live, edited);
    let generate = "Compute the toolpath (applies the edits first)";
    let apply = format!("Apply the edits of this page ({} undoes)", chord("Z"));
    let picked = super::super::layout::pane_row(ui, |ui| {
        let row = egui::vec2(ui.available_width(), solidcraft_ui_kit::row_height().max(ui.spacing().interact_size.y));
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(row, layout, |ui| {
            let mut picked = None;
            if kit_primary(ui, true, super::GENERATE).on_hover_text(generate).clicked() {
                picked = Some(Verb::Generate);
            }
            // A number in the field that is being typed is an edit too.
            let on = edited || super::super::fields::numeric::editing(ui);
            let dark = crate::feedback::apply_hint(params, &state.op_ui.params, true).unwrap_or_default();
            let hint = if ahead { crate::feedback::APPLY_REFUSED } else { apply.as_str() };
            if kit_button(ui, on, false, "Apply").on_hover_text(hint).on_disabled_hover_text(dark).clicked() {
                picked = Some(Verb::Apply);
            }
            let close = if edited { "Apply the edits and close this page" } else { "Close this page" };
            if kit_button(ui, true, false, "Close").on_hover_text(close).clicked() {
                picked = Some(Verb::Close);
            }
            // D34: the quiet line beside the buttons, only when it says something.
            if let Some(line) = state.esc_footer() {
                ui.add(egui::Label::new(egui::RichText::new(line).small().weak()).truncate());
            }
            picked
        })
        .inner
    });
    match picked {
        Some(Verb::Generate) => {
            start_exit_pick::disarm(state);
            state.generate_operation(target);
        }
        Some(Verb::Apply) => {
            start_exit_pick::disarm(state);
            state.apply_operation_params(target);
        }
        Some(Verb::Close) => state.close_operation_editor(target),
        None => {}
    }
}

/// The one verb that was clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verb {
    Generate,
    Apply,
    Close,
}

/// The refusal of the last thing that the page asked for.
fn refusal(ui: &mut Ui, state: &mut State, target: &str) {
    let inks = text_inks(ui, &state.session_prefs);
    // #5887: a generation failure that stands on the operation is told in
    // the Issues card, once. The page does not repeat it; the spot it names
    // stays a link, in its own short words. A refusal of another kind (the
    // worker did not start, a pick refused) is never hidden.
    let stored = model::find_by_name(&state.world, target)
        .is_some_and(|e| OperationState::read(state, &e).path == Word::Failed);
    let msg = state.error_for(ErrorScope::Operation).map(str::to_owned);
    let told_in_issues = stored && msg.as_deref().is_some_and(|m| m.starts_with(crate::gen_worker::GENERATE_FAILED));
    if told_in_issues {
        if let Some(p) = state.refusal_focus() {
            let text = egui::RichText::new("Show where it failed").color(inks.error).underline();
            let r = super::super::error_text::error_rich(ui, text, "Show where it failed", true);
            if r.on_hover_text(REFUSAL_LINK_HINT).clicked() {
                crate::actions::frame_at(state, p);
            }
        }
    } else if let Some(msg) = msg {
        // #5502: a long refusal scrolls in its own small region, so the verbs
        // under it never leave the card; the whole text stays one scroll
        // away, never cut.
        egui::ScrollArea::vertical()
            .id_salt("op_refusal")
            .max_height(REFUSAL_MAX_H)
            .min_scrolled_height(0.0)
            .auto_shrink([false, true])
            .show(ui, |ui| refusal_line(ui, state, &msg, inks.error));
    }
}

/// Agie-only: an inspection source on a setup that mounts the Agie machine.
fn inspection(ui: &mut Ui, state: &mut State, target: &str, live: Option<&Operation>, edited: bool) {
    let live_inspection = live.filter(|op| {
        operation::has_agie_inspection_source(op) && super::super::agie_inspection::agie_mounted(&state.world, op.setup.as_deref())
    });
    let Some(op) = live_inspection else { return };
    if matches!(&op.params, operation::OpParams::WireContour(w) if w.condition.is_empty()) {
        super::super::layout::hint(ui, "Nominal inspection only. No machining condition is assigned.");
    }
    let export = CommandKind::ExportAgieInspection(target.to_owned());
    let why_not = state.browser_refusal_of(&export).or_else(|| edited.then_some("Apply the changes before exporting"));
    let hint = "Nominal inspection only. Physical stock XY is unknown. The native piece uses zero length, width and working steps.";
    let r = kit_button(ui, why_not.is_none(), false, "Export Agie inspection setup").on_hover_text(hint);
    if r.on_disabled_hover_text(why_not.unwrap_or_default()).clicked() {
        state.pending.push_back(export);
    }
}
