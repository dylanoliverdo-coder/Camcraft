//! The overwrite prompt (#3608): a modal over the shell while a Save waits on
//! `state.save_guard.held`, because the project file on disk changed after
//! the window opened or saved it. The three
//! buttons answer through `actions::resolve_overwrite`; Escape or the
//! close button is Cancel. Enter answers nothing: a decision prompt has no
//! default answer (#6176).
//!
//! Provenance: our own layout, the unsaved-changes prompt's shape; the kit's
//! `Confirm`. No HSMWorks material.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use crate::actions;
use crate::save_guard::{OverwriteChoice, file_name};
use crate::state::State;

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(path) = state.save_guard.held.as_ref() else {
        return;
    };
    let name = file_name(path);
    // Save As, the answer that keeps the file on disk, is the primary one;
    // Overwrite is the secondary left action. Only a click answers.
    let labels = super::kit_prompt::Labels { ok: "Save As", left: Some("Overwrite"), cancel: "Cancel" };
    let title = format!("{name}: the file on disk changed");
    let answer = super::kit_prompt::ask(ctx, Id::unique("overwrite-prompt"), ("status_warning", &title, Tone::Warning), &labels, super::kit_prompt::takes_keys(state, super::kit_prompt::Prompt::Overwrite), |ui| {
        super::kit_prompt::message(ui, format!(
            "{name} on disk changed after this window opened or saved it. \
             Overwrite puts your document in place of that file. \
             Save As writes your document to a new file and does not change the file on disk."
        ));
    });
    let choice = answer.map(|action| match action {
        Action::Ok => OverwriteChoice::SaveAs,
        Action::Apply => OverwriteChoice::Overwrite,
        _ => OverwriteChoice::Cancel,
    });
    if let Some(choice) = choice {
        actions::resolve_overwrite(state, choice);
    }
}
