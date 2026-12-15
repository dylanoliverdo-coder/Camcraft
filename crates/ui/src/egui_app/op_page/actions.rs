//! The operation page's fixed bottom bar and the one refusal line above it
//! (moved from `op_page.rs` for #5502). The legacy page shows six verbs;
//! the plan-B page shows Generate, Apply and Close, and keeps Clear
//! toolpath and Delete operation in its more-menu.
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
use super::super::layout::{Action, ActionKind, BarInks, action_bar};
use super::REFUSAL_LINK_HINT;
use crate::operation_state::{OperationState, Word};

/// Which verb set the bar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verbs {
    /// Generate, Apply, Clear toolpath, Close, Delete operation (and the
    /// Agie inspection export where it applies).
    Legacy,
    /// Generate, Apply, Close (#5502).
    PlanB,
}

/// One verb of the bar; the clicked index maps back through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verb {
    Generate,
    Apply,
    Clear,
    Close,
    Delete,
    Inspect,
}

/// The tallest the plan-B page's refusal line grows before it scrolls.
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

/// The fixed bottom bar, with the one refusal line above it.
pub(super) fn actions(ui: &mut Ui, state: &mut State, target: &str, live: Option<&Operation>, exists: bool, verbs: Verbs) {
    let unchanged = live.is_some_and(|o| o.params == state.op_ui.params && o.area == state.op_ui.area);
    // Apply never reads as a dead button: the hint says why it is dark,
    // or which edited field the door will refuse (crate::feedback).
    let apply_hint = crate::feedback::apply_hint(live.map(|o| &o.params), &state.op_ui.params, unchanged);
    let has_path =
        exists && model::find_by_name(&state.world, target).is_some_and(|e| model::has_toolpath(&state.world, &e));
    let inks = text_inks(ui, &state.world);
    // #5887: a generation failure that stands on the operation is told in
    // the Issues card, once. The page does not repeat it; the spot it names
    // stays a link, in its own short words. A refusal of another kind (the
    // worker did not start, a pick refused) is never hidden.
    let stored = model::find_by_name(&state.world, target)
        .is_some_and(|e| OperationState::of(&state.world, &e).word == Word::Failed);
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
        // #5502: on the plan-B page a long refusal scrolls in its own
        // small region, so the verbs under it never leave the card; the
        // whole text stays one scroll away, never cut.
        let refusal = |ui: &mut Ui, state: &mut State| refusal_line(ui, state, &msg, inks.error);
        match verbs {
            Verbs::Legacy => refusal(ui, state),
            Verbs::PlanB => {
                egui::ScrollArea::vertical()
                    .id_salt("op_refusal")
                    .max_height(REFUSAL_MAX_H)
                    .min_scrolled_height(0.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| refusal(ui, state));
            }
        }
    } else if !unchanged && let Some(why) = &apply_hint {
        // Enabled, but the door will refuse: a safety line, not help.
        ui.colored_label(inks.warn, why);
    }
    // Agie-only: an inspection source on a setup that mounts the Agie machine.
    let live_inspection = live.filter(|op| operation::has_agie_inspection_source(op)
        && super::super::agie_inspection::agie_mounted(&state.world, op.setup.as_deref()));
    if live_inspection.is_some_and(|op| matches!(&op.params, operation::OpParams::WireContour(w) if w.condition.is_empty())) {
        super::super::layout::hint(ui, "Nominal inspection only. No machining condition is assigned.");
    }
    let commit_hint = format!("Commit the edited parameters ({} undoes)", chord("Z"));
    let clear_hint = format!("Remove the generated path and keep the operation ({} restores it)", chord("Z"));
    let delete_hint = format!("Delete the operation and its toolpath ({} restores both)", chord("Z"));
    let inspect = live_inspection
        .map(|_| CommandKind::ExportAgieInspection(target.to_owned()));
    let inspection_refusal = inspect.as_ref().and_then(|cmd| state.browser_refusal_of(cmd)).or_else(|| {
        (!unchanged || (inspect.is_some() && live.is_some_and(|op| op.src != state.op_ui.src())))
            .then_some("Apply the changes before exporting")
    });
    let all = [
        (Verb::Generate, Action { label: super::GENERATE, kind: ActionKind::Primary, enabled: true, hint: Some("Compute the toolpath (applies pending edits first)"), why_not: None }),
        (Verb::Apply, Action {
            label: "Apply",
            kind: ActionKind::Secondary,
            enabled: !unchanged || super::super::fields::numeric::editing(ui),
            hint: apply_hint.as_deref().or(Some(commit_hint.as_str())),
            why_not: apply_hint.as_deref(),
        }),
        (Verb::Clear, Action {
            label: "Clear toolpath",
            kind: ActionKind::Secondary,
            enabled: has_path,
            hint: Some(clear_hint.as_str()),
            why_not: Some("Nothing generated yet - there is no toolpath to clear"),
        }),
        (Verb::Close, Action {
            label: "Close",
            kind: ActionKind::Secondary,
            enabled: true,
            hint: Some("Close this editor without deleting the operation"),
            why_not: None,
        }),
        (Verb::Delete, Action {
            label: "Delete operation",
            kind: ActionKind::Destructive,
            enabled: exists,
            hint: Some(delete_hint.as_str()),
            why_not: Some("The operation is gone"),
        }),
        (Verb::Inspect, Action {
            label: "Export Agie inspection setup",
            kind: ActionKind::Secondary,
            enabled: inspection_refusal.is_none(),
            hint: Some("Nominal inspection only. Physical stock XY is unknown. The native piece uses zero length, width and working steps."),
            why_not: inspection_refusal,
        }),
    ];
    let shown = |v: Verb| match (verbs, v) {
        (_, Verb::Inspect) => inspect.is_some(),
        (Verbs::PlanB, Verb::Clear | Verb::Delete) => false,
        _ => true,
    };
    let (keys, bar): (Vec<Verb>, Vec<Action<'_>>) = all.into_iter().filter(|(v, _)| shown(*v)).unzip();
    let bar_inks = BarInks { danger: inks.error };
    match action_bar(ui, &bar, &bar_inks).and_then(|i| keys.get(i).copied()) {
        Some(Verb::Generate) => {
            start_exit_pick::disarm(state);
            state.generate_operation(target);
        }
        Some(Verb::Apply) => {
            start_exit_pick::disarm(state);
            state.apply_operation_params(target);
        }
        Some(Verb::Clear) => state.pending.push_back(CommandKind::ClearToolpath(target.to_owned())),
        Some(Verb::Close) => state.close_operation_editor(target),
        Some(Verb::Delete) => state.pending.push_back(CommandKind::DeleteOperation(target.to_owned())),
        Some(Verb::Inspect) => state.pending.extend(inspect),
        None => {}
    }
}
