//! The unsaved-changes prompt (#107): a modal over the shell while a New,
//! Open or Quit waits on `state.unsaved_prompt`. The three buttons answer
//! through the command queue (`actions::resolve_unsaved`); Escape or the
//! close button is Cancel. Enter answers nothing: a decision prompt has no
//! default answer (#6176). Drawn by the kit `Confirm` (`kit_prompt`, #5958).
//!
//! Provenance: our own layout, specced from common desktop-editor
//! save-on-close prompts; the kit's `Confirm`. No HSMWorks material.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use crate::actions;
use crate::state::State;
use crate::unsaved::{UnsavedChoice, held_verb};

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(held) = state.unsaved_prompt.as_ref() else {
        return;
    };
    let verb = held_verb(held);
    let name = state
        .project_path
        .as_ref()
        .and_then(|path| path.file_name())
        .map_or_else(|| String::from("Untitled"), |n| n.to_string_lossy().into_owned());
    let labels = super::kit_prompt::Labels { ok: "Save", left: Some("Don't Save"), cancel: "Cancel" };
    let answer = super::kit_prompt::ask(ctx, Id::unique("unsaved-prompt"), ("status_warning", "Unsaved changes", Tone::Warning), &labels, super::kit_prompt::takes_keys(state, super::kit_prompt::Prompt::Unsaved), |ui| {
        super::kit_prompt::message(ui, format!("Save the changes to {name} before {verb}?"));
    });
    let choice = answer.map(|action| match action {
        Action::Ok => UnsavedChoice::Save,
        Action::Apply => UnsavedChoice::DontSave,
        _ => UnsavedChoice::Cancel,
    });
    if let Some(choice) = choice {
        actions::resolve_unsaved(state, choice);
    }
}
