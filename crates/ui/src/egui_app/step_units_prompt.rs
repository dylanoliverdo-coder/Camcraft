//! The length-unit prompt (#1874): a modal over the shell while a STEP
//! import waits on `state.step_units_ask`. The file states no length unit,
//! so the user states the unit that it was drawn in; the answer goes
//! through the command queue (`CommandKind::ResolveStepUnits`) and imports
//! the file again in that unit. Escape or the close button is
//! Cancel, which imports nothing. Enter answers nothing: a unit is a safety
//! choice (a wrong one scales the part), so only a click picks it. Drawn by the kit `Confirm` (`kit_prompt`, #5958).
//! Provenance: our own layout over the kit's `Confirm`, the same as
//! the unsaved-changes prompt. No HSMWorks material consulted.

use camcraft_app::units::Unit;
use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use crate::state::{CommandKind, State};

/// The prompt's title.
pub(crate) const TITLE: &str = "Length unit";
/// The answer buttons.
pub(crate) const MILLIMETERS: &str = "Millimeters (mm)";
pub(crate) const INCHES: &str = "Inches (in)";
pub(crate) const CANCEL: &str = "Cancel";

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(ask) = state.step_units_ask.as_ref() else {
        return;
    };
    let name = ask
        .path
        .file_name()
        .map_or_else(|| ask.path.display().to_string(), |n| n.to_string_lossy().into_owned());
    let labels = super::kit_prompt::Labels { ok: MILLIMETERS, left: Some(INCHES), cancel: CANCEL };
    let answer = super::kit_prompt::ask(ctx, Id::unique("step-units-prompt"), ("help", TITLE, Tone::Info), &labels, super::kit_prompt::takes_keys(state, super::kit_prompt::Prompt::StepUnits), |ui| {
        super::kit_prompt::message(ui, format!("{name} states no length unit."));
        super::kit_prompt::message(ui, "Choose the unit that the model was drawn in. CamCraft does not guess the unit.");
    });
    if let Some(action) = answer {
        let unit = match action {
            Action::Ok => Some(Unit::Millimeters),
            Action::Apply => Some(Unit::Inches),
            _ => None,
        };
        state.pending.push_back(CommandKind::ResolveStepUnits(unit));
    }
}
