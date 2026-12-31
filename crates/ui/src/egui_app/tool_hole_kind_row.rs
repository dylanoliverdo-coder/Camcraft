//! The tool editor's reamer and counterbore rows (#3573): a reamer's lead
//! angle and front diameter, a counterbore's pilot diameter and pilot
//! length, and the seeding that keeps a draft sane when the kind changes.
//! Draft fields only; Apply / Add tool carries them through `ChangeTool`
//! / `AddTool`, so an edit is one undo step.
//!
//! Provenance: reamer and counterbore terms of the public machine-tool
//! handbooks, over `tools::hole_kinds`; our own widget. No vendor material
//! consulted.

use egui::Ui;

use camcraft_app::tools::ToolKind;

use crate::state::{State, ToolUi};

use super::fields::{num_plain_row, num_row};
use super::layout::prop_row_hint;

/// Keep the lead and pilot fields sane for the draft's kind. A new
/// reamer starts with a 45 degree lead a tenth of its diameter deep, and
/// is not centre-cutting. A new counterbore starts with no pilot.
pub(super) fn seed(draft: &mut ToolUi) {
    let d = draft.diameter;
    match draft.tool_kind() {
        ToolKind::Reamer => {
            if !(draft.tip_angle > 0.0 && draft.tip_angle < 180.0) {
                draft.tip_angle = 90.0;
            }
            if !(draft.tip_diameter > 0.0 && draft.tip_diameter < d) {
                draft.tip_diameter = d * 0.8;
            }
            draft.center_cutting = false;
        }
        ToolKind::Counterbore => {
            if !(draft.tip_diameter > 0.0 && draft.tip_diameter < d) {
                draft.tip_diameter = 0.0;
            }
            if draft.tip_diameter == 0.0 {
                draft.width = 0.0;
            } else if !(draft.width > 0.0 && draft.width < draft.flute_len) {
                draft.width = draft.flute_len * 0.25;
            }
        }
        // #897: a spot drill needs a point; a center drill a cone, a pilot
        // and its length (a 60 degree cone, a pilot 40 percent of the body).
        ToolKind::SpotDrill => {
            if !(draft.tip_angle > 0.0 && draft.tip_angle < 180.0) {
                draft.tip_angle = 90.0;
            }
        }
        ToolKind::CenterDrill => {
            if !(draft.tip_angle > 0.0 && draft.tip_angle < 180.0) {
                draft.tip_angle = 60.0;
            }
            if !(draft.tip_diameter > 0.0 && draft.tip_diameter < d) {
                draft.tip_diameter = d * 0.4;
            }
            if !(draft.width > 0.0 && draft.width < draft.flute_len) {
                draft.width = draft.flute_len * 0.25;
            }
        }
        _ => {}
    }
}

/// The rows, shown only for a reamer or a counterbore.
pub(super) fn rows(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    match state.tool_ui.tool_kind() {
        ToolKind::Reamer => {
            prop_row_hint(ui, "Lead angle (deg)", "the included angle of the lead chamfer - 90 is a 45-degree lead; 0 is a square front", |ui| {
                num_plain_row(ui, &mut state.tool_ui.tip_angle)
            });
            prop_row_hint(ui, "Front diameter", "the diameter the lead chamfer starts at; 0 is a square front", |ui| {
                num_row(ui, u, &mut state.tool_ui.tip_diameter)
            });
        }
        ToolKind::Counterbore => {
            prop_row_hint(ui, "Pilot diameter", "0 is no pilot; no operation cuts with a piloted counterbore yet", |ui| {
                num_row(ui, u, &mut state.tool_ui.tip_diameter)
            });
            prop_row_hint(ui, "Pilot length", "the pilot below the cutting face; the flute length includes it", |ui| {
                num_row(ui, u, &mut state.tool_ui.width)
            });
        }
        ToolKind::SpotDrill => {
            prop_row_hint(ui, "Point angle (deg)", "the included angle of the point - 90 or 120 are common; one 90-degree head also cuts a chamfer", |ui| {
                num_plain_row(ui, &mut state.tool_ui.tip_angle)
            });
        }
        ToolKind::CenterDrill => {
            prop_row_hint(ui, "Cone angle (deg)", "the included angle of the countersink cone behind the pilot - 60 by the standards", |ui| {
                num_plain_row(ui, &mut state.tool_ui.tip_angle)
            });
            prop_row_hint(ui, "Pilot diameter", "the diameter of the pilot at the tip; no operation cuts with a center drill yet", |ui| {
                num_row(ui, u, &mut state.tool_ui.tip_diameter)
            });
            prop_row_hint(ui, "Pilot length", "the pilot below the cone; the flute length includes it", |ui| {
                num_row(ui, u, &mut state.tool_ui.width)
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(kind: usize) -> ToolUi {
        let mut d = ToolUi { kind, ..ToolUi::default() };
        d.diameter = 10.0;
        d.flute_len = 20.0;
        d.rpm = 2000.0;
        d.feed = 200.0;
        d
    }

    #[test]
    fn the_kind_numbers_name_the_hole_kinds() {
        assert_eq!(draft(24).tool_kind(), ToolKind::Reamer);
        assert_eq!(draft(25).tool_kind(), ToolKind::Counterbore);
    }

    #[test]
    fn the_spot_kinds_seed_a_sane_draft() {
        assert_eq!(draft(26).tool_kind(), ToolKind::SpotDrill);
        assert_eq!(draft(27).tool_kind(), ToolKind::CenterDrill);
        let mut s = draft(26);
        s.tip_angle = 0.0;
        seed(&mut s);
        assert_eq!(s.tip_angle, 90.0);
        assert_eq!(s.to_tool().why_not_sane(), None);
        let mut c = draft(27);
        c.tip_angle = 0.0;
        seed(&mut c);
        assert_eq!((c.tip_angle, c.tip_diameter, c.width), (60.0, 4.0, 5.0));
        assert_eq!(c.to_tool().why_not_sane(), None);
    }

    #[test]
    fn a_new_reamer_draft_is_a_sane_tool_with_a_lead() {
        let mut d = draft(24);
        // A drill's point angle and no front: the seed gives the lead.
        d.tip_angle = 0.0;
        seed(&mut d);
        assert_eq!((d.tip_angle, d.tip_diameter, d.center_cutting), (90.0, 8.0, false));
        let tool = d.to_tool();
        assert_eq!(tool.kind, ToolKind::Reamer);
        assert_eq!(tool.why_not_sane(), None);
        // A stated lead is kept.
        d.tip_angle = 60.0;
        d.tip_diameter = 9.0;
        seed(&mut d);
        assert_eq!((d.tip_angle, d.tip_diameter), (60.0, 9.0));
    }

    #[test]
    fn a_new_counterbore_draft_has_no_pilot_and_a_stated_pilot_gets_a_length() {
        let mut d = draft(25);
        // A blade width left by another kind is no pilot length.
        d.width = 3.0;
        seed(&mut d);
        assert_eq!((d.tip_diameter, d.width), (0.0, 0.0));
        assert_eq!(d.to_tool().why_not_sane(), None);
        d.tip_diameter = 6.0;
        seed(&mut d);
        assert_eq!(d.width, 5.0);
        assert_eq!(d.to_tool().why_not_sane(), None);
        // A pilot as wide as the cutter is dropped, with its length.
        d.tip_diameter = 10.0;
        seed(&mut d);
        assert_eq!((d.tip_diameter, d.width), (0.0, 0.0));
    }

    #[test]
    fn leaving_a_hole_kind_drops_the_tip_diameter() {
        let mut d = draft(24);
        seed(&mut d);
        d.kind = 0;
        super::super::tool_taper_tip_row::seed(&mut d);
        assert_eq!(d.tip_diameter, 0.0);
    }
}
