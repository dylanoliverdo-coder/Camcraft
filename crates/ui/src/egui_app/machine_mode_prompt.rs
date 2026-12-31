//! The machine-mode prompt (#5489): a modal over the shell while a mode
//! switch waits on `state.mode_prompt`. It asks before the document's or
//! active setup's machine is replaced and names the operations and the post
//! that the new machine does not take. Switch and Cancel answer through the
//! command queue (`CommandKind::ResolveMachineMode`); Escape or the close
//! button is Cancel. Enter answers nothing: a decision prompt has no
//! default answer (#6176). Drawn by the kit `Confirm` (`kit_prompt`, #6002).
//!
//! Provenance: our own layout over the kit's `Confirm`, after the unsaved
//! prompt (#107). No HSMWorks material.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use crate::state::{CommandKind, State};

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(held) = state.mode_prompt.as_ref() else {
        return;
    };
    let question = held.question();
    let findings = held.findings();
    let labels = super::kit_prompt::Labels { ok: "Switch", left: None, cancel: "Cancel" };
    let header = if findings.is_empty() {
        ("help", "Switch machine mode", Tone::Info)
    } else {
        ("status_warning", "Switch machine mode", Tone::Warning)
    };
    let answer = super::kit_prompt::ask(
        ctx,
        Id::unique("machine-mode-prompt"),
        header,
        &labels,
        super::kit_prompt::takes_keys(state, super::kit_prompt::Prompt::MachineMode),
        |ui| {
            super::kit_prompt::message(ui, question);
            for line in &findings {
                super::kit_prompt::message(ui, line);
            }
            if !findings.is_empty() {
                super::kit_prompt::message(ui, "The post refuses what does not fit. Undo restores the old machine.");
            }
        },
    );
    if let Some(action) = answer {
        state.pending.push_back(CommandKind::ResolveMachineMode(action == Action::Ok));
    }
}
