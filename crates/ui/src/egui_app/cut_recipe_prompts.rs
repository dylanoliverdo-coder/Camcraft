//! The two questions of the cut recipe windows (#6301): Replace a saved recipe
//! and Delete one. Both are kit prompts (`kit_prompt::ask`), so the order and
//! the keys are set in one place: the confirm names the recipe, Enter answers
//! nothing, Escape and Cancel close only the question.
//! Provenance: our own glue over `kit_prompt`; no vendor material.

use egui::{Context, Id};
use solidcraft_ui_kit::{Action, Tone};

use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::state::State;

/// Prompt id of the Replace question (the tests read its rect).
pub(in crate::egui_app) const REPLACE_ID: &str = "cut-recipe-replace-prompt";
/// Prompt id of the Delete question.
pub(in crate::egui_app) const DELETE_ID: &str = "cut-recipe-delete-prompt";

pub(super) fn replace(ctx: &Context, state: &State, name: &str) -> Option<Action> {
    let ok = kit_prompt::named("Replace", &[name.to_owned()]);
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    kit_prompt::ask(ctx, Id::unique(REPLACE_ID), ("status_warning", "Replace in the recipe library", Tone::Warning), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Replace '{name}' in the recipe library?"));
    })
}

pub(super) fn delete(ctx: &Context, state: &State, name: &str) -> Option<Action> {
    let ok = kit_prompt::named("Delete", &[name.to_owned()]);
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    kit_prompt::ask(ctx, Id::unique(DELETE_ID), ("delete", "Delete from the recipe library", Tone::Danger), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Delete '{name}' from the recipe library? This edits the file and cannot be undone."));
    })
}

/// Whether a cut recipe window (Save or Apply) is open now, with its draft in it.
pub(in crate::egui_app) fn is_open(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<Option<super::Dialog>>(super::draft_id()).flatten().is_some())
}
