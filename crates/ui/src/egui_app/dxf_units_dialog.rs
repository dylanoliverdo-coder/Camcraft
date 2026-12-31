//! The DXF units prompt (#1863), also for an SVG without a physical size
//! (#5148, titled "SVG units"): a modal over the shell while a drawing
//! that states no unit waits on `state.dxf_units_prompt`. It shows the
//! drawing's size read each way, in millimeters and in inches, and asks
//! the user to choose. Millimeters and Inches answer through the command
//! queue; Cancel, Escape or the close button places nothing. Enter
//! answers nothing and the unit is never guessed.
//!
//! Provenance: our own layout over the kit's `Confirm` (`kit_prompt`, #5958), after the unsaved
//! prompt (#107); no vendor material consulted.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::units::Unit;

use crate::state::{CommandKind, State};

/// Millimeters per inch.
const MM_PER_IN: f64 = 25.4;

/// A size number for the prompt: at most four decimals, no trailing zeros.
fn fmt(v: f64) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The two readings of a `width` x `height` drawing: as millimeters and as
/// inches, each with its size in the other unit.
pub(crate) fn readings(width: f64, height: f64) -> [String; 2] {
    [
        format!(
            "Read in millimeters: {} x {} mm ({} x {} in)",
            fmt(width),
            fmt(height),
            fmt(width / MM_PER_IN),
            fmt(height / MM_PER_IN)
        ),
        format!(
            "Read in inches: {} x {} in ({} x {} mm)",
            fmt(width),
            fmt(height),
            fmt(width * MM_PER_IN),
            fmt(height * MM_PER_IN)
        ),
    ]
}

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(prompt) = state.dxf_units_prompt.as_ref() else {
        return;
    };
    let file = prompt.source.label();
    let title = if prompt.source.is_svg() { "SVG units" } else { "DXF units" };
    let [mm, inch] = readings(prompt.width, prompt.height);
    let labels = super::kit_prompt::Labels { ok: "Millimeters", left: Some("Inches"), cancel: "Cancel" };
    let answer = super::kit_prompt::ask(ctx, Id::unique("dxf-units-prompt"), ("help", title, Tone::Info), &labels, super::kit_prompt::takes_keys(state, super::kit_prompt::Prompt::DxfUnits), |ui| {
        super::kit_prompt::message(ui, format!("{file} does not state its units. Choose the unit of its coordinates."));
        ui.add_space(4.0);
        super::kit_prompt::message(ui, mm);
        super::kit_prompt::message(ui, inch);
    });
    if let Some(action) = answer {
        let units = match action {
            Action::Ok => Some(Unit::Millimeters),
            Action::Apply => Some(Unit::Inches),
            _ => None,
        };
        state.pending.push_back(CommandKind::ResolveDxfUnits(units));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_state_both_units_both_ways() {
        let [mm, inch] = readings(80.0, 20.0);
        assert_eq!(mm, "Read in millimeters: 80 x 20 mm (3.1496 x 0.7874 in)");
        assert_eq!(inch, "Read in inches: 80 x 20 in (2032 x 508 mm)");
    }
}
