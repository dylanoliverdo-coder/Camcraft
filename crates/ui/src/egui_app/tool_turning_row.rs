//! The tool editor's turning cutting-data rows (#891): a lathe tool's
//! surface speed (m/min, ft/min in an inch document), feed per rev and
//! its own max-rpm clamp - the numbers a turning operation posts as
//! G96 / per-rev F. The draft fields only; Apply carries them through
//! `ChangeTool` like every other tool number, so they are undoable.
//!
//! Provenance: our own widget over `camcraft_tools::turning_data`
//! (machine-tool handbook turning relations); no vendor material.

use egui::Ui;

use camcraft_app::cutting_turn;
use camcraft_app::tools::TurningData;
use camcraft_app::turning_data::{MAX_FEED_PER_REV, MAX_RPM_CLAMP, MAX_VC};
use camcraft_app::units::{MM_PER_INCH, Unit};

use crate::state::State;

use super::layout::{check_row, checkbox, consequence, drag_row, list_row, prop_row};

/// m per foot, for the ft/min lens of an inch document.
const M_PER_FT: f64 = 0.3048;

/// The rows, shown for the lathe steels the turning table speaks for.
pub(super) fn turning_rows(ui: &mut Ui, state: &mut State) {
    if !cutting_turn::tabulated(state.tool_ui.tool_kind()) {
        return;
    }
    let u = state.units();
    let mut on = state.tool_ui.turning.is_some();
    check_row(ui, "Constant surface speed (G96 + feed per rev)", &mut on);
    if !on {
        state.tool_ui.turning = None;
        consequence(
            ui,
            "unstated: the turning operations post this tool's rpm (G97)",
        );
        return;
    }
    let t = state.tool_ui.turning.get_or_insert(TurningData {
        vc: 150.0,
        feed_per_rev: 0.15,
        max_rpm: None,
    });
    let inch = u == Unit::Inches;
    let (vs, ls) = if inch {
        (1.0 / M_PER_FT, 1.0 / MM_PER_INCH)
    } else {
        (1.0, 1.0)
    };
    prop_row(ui, "Surface speed", |ui| {
        turning_value(
            ui,
            &mut t.vc,
            vs,
            MAX_VC,
            1.0,
            0,
            if inch { " ft/min" } else { " m/min" },
        );
    });
    prop_row(ui, "Feed per rev", |ui| {
        turning_value(
            ui,
            &mut t.feed_per_rev,
            ls,
            MAX_FEED_PER_REV,
            0.001,
            4,
            if inch { " in/rev" } else { " mm/rev" },
        );
    });
    let mut capped = t.max_rpm.is_some();
    prop_row(ui, "Max rpm", |ui| {
        super::fields::named(checkbox(ui, &mut capped, ""), "Limit max rpm");
        if capped {
            let m = t.max_rpm.get_or_insert(3000.0);
            turning_value(ui, m, 1.0, MAX_RPM_CLAMP, 10.0, 0, " rpm");
        } else {
            t.max_rpm = None;
            list_row(ui, "the machine's maximum alone");
        }
    });
    consequence(
        ui,
        "G96 needs a clamp: the lower of this and the machine's spindle maximum - with neither stated the post refuses",
    );
}

/// Display units are a lens. Only an edit converts back; 0 is left to
/// the command's positive-value validation.
fn turning_value(
    ui: &mut Ui,
    stored: &mut f64,
    scale: f64,
    max: f64,
    speed: f64,
    decimals: usize,
    suffix: &str,
) {
    let mut shown = *stored * scale;
    let upper = max * scale;
    let field = super::fields::numeric::Field {
        suffix,
        max_decimals: Some(decimals),
        ..super::fields::numeric::Field::new(speed)
    };
    if drag_row(ui, &mut shown, 0.0..=upper, field).changed() {
        // Keyboard and accessibility edits can go past DragValue's range
        // when its passive clamp is disabled.
        let edited = shown.clamp(0.0, upper);
        *stored = if edited == upper { max } else { edited / scale };
    }
}

#[cfg(test)]
mod tests {
    use camcraft_app::tools::{TurningData, catalog};

    use crate::state::ToolUi;

    #[test]
    fn the_editor_draft_carries_the_turning_data_through_apply() {
        let insert = catalog().into_iter().find(|(n, _)| *n == "TN-1600-0R8").map(|(_, t)| t);
        let Some(mut t) = insert else { panic!("catalog insert") };
        assert_eq!(ToolUi::from_tool("TN", &t, true).to_tool().turning, None, "unstated stays unstated");
        let d = TurningData { vc: 170.0, feed_per_rev: 0.2, max_rpm: Some(2500.0) };
        t.turning = Some(d);
        assert_eq!(ToolUi::from_tool("TN", &t, true).to_tool().turning, Some(d), "stated data survives an Apply");
    }
}
