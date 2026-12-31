//! The Measure tool's readout (#5176): a small panel floating over the 3D
//! view's top-left corner while the tool is armed - the lines the app
//! writes for the picks (`camcraft_app::pick::measure`), a WCS / World
//! switch, Clear and Close. Escape closes it too, but only when nothing
//! nearer the user wants the key: the Display menu (which closes on it),
//! a modal dialog, a popup or a focused text field. View state only.
//!
//! Provenance: our own panel; no vendor material.

use camcraft_app::pick::measure::Frame;

use crate::state::State;

use crate::egui_app::layout::{Look, Seg, kit_segments};

const FRAME_HINT: &str = "WCS: numbers in the active setup's work coordinate system - the frame the program is written in. World: numbers in the frame the view is drawn in.";

/// The panel's title and controls: the tests read the same words.
pub(crate) const TITLE: &str = "Measure";
pub(crate) const WCS: &str = "WCS";
pub(crate) const WORLD: &str = "World";
pub(crate) const CLEAR: &str = "Clear picks";
pub(crate) const CLOSE: &str = "Close Measure";

/// How far the panel stands in from the pane's top-left corner, px.
const INSET: f32 = 12.0;

/// Draw the panel while the tool is armed (nothing otherwise).
pub(crate) fn draw(ui: &egui::Ui, state: &mut State, pane: egui::Rect) {
    if !crate::measure_pick::collecting(state) {
        return;
    }
    let lines = crate::measure_pick::lines(state);
    let mut frame = state.handle_bar.measure.frame;
    let (mut clear, mut close) = (false, false);
    egui::Area::new(egui::Id::unique("viewport-measure-panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(pane.min + egui::vec2(INSET, INSET))
        .constrain_to(pane)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width((pane.width() * 0.5).max(240.0));
                ui.strong(TITLE).on_hover_text(FRAME_HINT);
                ui.horizontal(|ui| {
                    // The segments' hover is their words; what each frame
                    // means is on the title's tip.
                    let opts = [Seg::new(Frame::Wcs, WCS), Seg::new(Frame::World, WORLD)];
                    kit_segments(ui, "Frame", &mut frame, &opts, Look::Inline);
                });
                ui.separator();
                for line in &lines {
                    ui.label(line);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    clear = ui.button(CLEAR).on_hover_text("Forget the picks and measure again.").clicked();
                    close = ui.button(CLOSE).on_hover_text("Stop measuring. The view's clicks pick as before.").clicked();
                });
            });
        });
    if frame != state.handle_bar.measure.frame {
        crate::measure_pick::set_frame(state, frame);
    }
    if clear {
        crate::measure_pick::clear(state);
    }
    let ctx = ui.ctx();
    let others_want_escape = state.display_menu_open
        || egui::Popup::is_any_open(ctx)
        || ctx.memory(|m| m.top_modal_layer().is_some() || m.focused().is_some());
    let escape = !others_want_escape && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if close || escape {
        crate::measure_pick::disarm(state);
    }
}

#[cfg(test)]
#[path = "measure_panel_tests.rs"]
mod tests;
