//! The Engrave page's typed text (#7195): the Source list's "New text…"
//! opens the Stock page's text form here. "Engrave this text" places the
//! text as a stock profile and makes it the operation's Source, in one
//! undo step; with a typed text as the Source, "Update text" changes that
//! profile in one undo step. The text stays a shared stock profile
//! (decision `docs/decisions/7195-engrave-text-on-page.md`).
//!
//! Provenance: our own page over this repo's `InsertText`,
//! `EditOperationLinks`, `MoveSketch` and `DeleteEntity`; no vendor
//! material consulted.

use egui::{RichText, Ui};

use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;
use camcraft_app::{setup, sketch};

use crate::state::{CommandKind, State, TypedText};

use super::layout::{button, button_enabled, list_row};

/// The Source list's entry that opens the form.
pub(crate) const NEW_TEXT: &str = "New text…";

/// Does this kind take a typed text on its page? Engrave only.
pub(super) fn offers_text(params: &OpParams) -> bool {
    matches!(params, OpParams::Engrave { .. })
}

/// The setup an operation cuts in: its own, or the active one for a draft.
pub(super) fn op_setup(state: &State, live: Option<&Operation>) -> Option<String> {
    live.map_or_else(|| setup::active(&state.world), |o| o.setup.clone())
}

/// The text form of operation `target`, under its Source row.
pub(super) fn text_group(ui: &mut Ui, state: &mut State, target: &str, live: Option<&Operation>) {
    if !offers_text(&state.op_ui.params) {
        return;
    }
    let src = (state.op_ui.src_kind == 1).then(|| state.op_ui.src_name.clone());
    let typed = src.and_then(|n| state.typed_text_of(&n).map(|t| (n, t)));
    let open = state.sketch_ui.text.as_ref().is_some_and(|d| d.op.as_deref() == Some(target));
    if !open {
        if let Some((name, _)) = typed {
            ui.horizontal(|ui| {
                list_row(ui, format!("Source is the typed text {name}"));
                if button(ui, "Edit text").on_hover_text("Change the text, its size or its place").clicked() {
                    state.edit_engrave_text(target, &name);
                }
            });
        }
        return;
    }
    follow_source(state, typed);
    let at = op_setup(state, live);
    let disabled_help = match sketch::stock_face(&state.world, at.as_deref()) {
        Ok(Some(_)) => None,
        Ok(None) => Some("Make a stock first to place text on its top face."),
        Err(why) => Some(why),
    };
    ui.add_space(4.0);
    ui.label(RichText::new("Typed text").strong());
    let Some(valid) = super::stock_text::text_fields(ui, state, disabled_help) else {
        return;
    };
    let Some(draft) = state.sketch_ui.text.as_ref() else {
        return;
    };
    let (options, setup_of, edits) = (draft.options.clone(), draft.setup.clone(), draft.edits.clone());
    ui.horizontal(|ui| {
        let kind = match edits {
            None => {
                let r = button_enabled(ui, valid, "Engrave this text")
                    .on_hover_text("Place this text on the stock top and make it this operation's Source (one undo step)");
                r.clicked().then(|| CommandKind::EngraveText { op: target.to_owned(), setup: setup_of, options })
            }
            Some((name, seeded)) => {
                let changed = options != seeded.options;
                let r = button_enabled(ui, valid && changed, "Update text")
                    .on_hover_text("Change this typed-text profile for every operation that engraves it (one undo step)");
                r.clicked().then_some(CommandKind::UpdateEngraveText { name, options })
            }
        };
        if let Some(kind) = kind {
            if let Some(draft) = state.sketch_ui.text.as_mut() {
                draft.picking = false;
            }
            state.pending.push_back(kind);
        }
        if button(ui, "Close text").clicked() {
            state.sketch_ui.text = None;
        }
    });
    ui.add_space(4.0);
}

/// The form edits the typed text that is the Source now: after a place, an
/// update, an undo or a new Source it takes that profile's values. While
/// the profile under it is unchanged the typed values stay.
fn follow_source(state: &mut State, typed: Option<(String, TypedText)>) {
    let Some(draft) = state.sketch_ui.text.as_mut() else {
        return;
    };
    let same = match (&draft.edits, &typed) {
        (None, None) => true,
        (Some((a, x)), Some((b, y))) => a == b && std::sync::Arc::ptr_eq(&x.data, &y.data) && x.options == y.options,
        _ => false,
    };
    if same {
        return;
    }
    if let Some((_, t)) = &typed {
        draft.options = t.options.clone();
        draft.picking = false;
    }
    draft.edits = typed;
}
