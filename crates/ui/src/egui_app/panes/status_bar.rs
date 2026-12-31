//! The status strip at the bottom of the shell, split from panes.rs
//! (#4393, the 400-line law); our own design notes.

use egui::{Rect, RichText, Sense, Ui};

use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::Tokens;

/// The status strip (bottom panel): the chips, the doors and the batch
/// fix, with the chrome the painted ground gives it. #5955: the status
/// message itself is a kit toast over the view (`view_notices`), and a
/// failure's whole text is in the Issues card.
pub fn status(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    let rect = Rect::from_min_size(ui.cursor().min, ui.available_size());
    // #5233: the strip sits on the panel ground (revD), with a hairline at
    // its top edge, not on the lighter header ground of the ribbon.
    ui.painter().rect_filled(rect, 0.0, pal.ink);
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, egui::Stroke::new(1.0, pal.border));
    let stale = state.gen_jobs.counts.stale;
    ui.horizontal(|ui| {
        // The widgets stand at the strip's right end (#157: the Debug info
        // door must stay reachable).
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // #157: the Debug info door, rightmost - the glyph when the
            // icon set is up, its name when it is not (headless frames
            // and a failed decode degrade to text, never to nothing).
            if crate::egui_app::debug_info::button(ui, icons).clicked() {
                // #2262: a dock tab like the other panels; the shell lands it.
                state.layout_request = Some(crate::state::LayoutRequest::ToggleDebugInfo);
            }
            // #1696: the Report door, next to it - opens the window that
            // fills GitHub's new-issue form in (the forms' promised
            // in-app "Report an Issue").
            if crate::egui_app::report::button(ui, icons).clicked() {
                state.report_open = !state.report_open;
            }
            // #5233: units, work offset and post, left of the doors.
            super::status_chips::show(ui, state, pal);
            // #183: the live MCP server says it is listening.
            if let Some(note) = crate::mcp_host::badge(state) {
                ui.label(RichText::new(note).color(pal.text_dim).small());
            }
            if stale > 0 {
                let button = ui.button(format!("Regenerate all stale ({stale})"));
                if button.clicked() {
                    crate::regenerate_actions::regenerate_stale(state);
                }
            }
        });
    });
    ui.allocate_rect(rect, Sense::hover());
}
