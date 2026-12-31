//! #4563: the UI scale. The user's choice (`State::ui_scale`, kept in the
//! per-user view file) becomes egui's zoom factor, so text, spacing, icons
//! and rows all grow together on a display that reports too small a scale.
//! Command+Plus (or Command+=) and Command+Minus step it, Command+0 puts 100 % back
//! (the command key is Cmd on macOS, Ctrl elsewhere).
//! egui's own keyboard zoom is turned off: it would change the zoom without
//! the setting, and the next frame would put the setting back.
//!
//! Provenance: our own wiring over egui's `Context::set_zoom_factor`, from
//! issue #4563 and common desktop zoom keys; no vendor material.

use camcraft_app::view::UiScale;
use egui::{Context, Key, Modifiers};

use crate::state::State;

/// Read the zoom keys of this frame and give the setting to egui. Each
/// frame of each shell calls it, from `shell::shell_layout`.
pub(crate) fn frame(ctx: &Context, state: &mut State) {
    let step = ctx.input_mut(|i| {
        if i.consume_key(Modifiers::COMMAND, Key::Plus) || i.consume_key(Modifiers::COMMAND, Key::Equals) {
            Some(1)
        } else if i.consume_key(Modifiers::COMMAND, Key::Minus) {
            Some(-1)
        } else if i.consume_key(Modifiers::COMMAND, Key::Num0) {
            Some(0)
        } else {
            None
        }
    });
    if let Some(by) = step {
        let next = if by == 0 { UiScale::default() } else { state.ui_scale.step(by) };
        if next != state.ui_scale {
            state.select_ui_scale(next);
        }
    }
    apply(ctx, state.ui_scale);
    // A value under the caret lands before a Quit judges the document.
    if state.caret_frame(super::fields::numeric::editing_ctx(ctx)) {
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }
}

/// Give `scale` to egui. The native shell also calls this before it starts
/// a frame, so the first frame and the 3D target size use the new zoom.
pub(crate) fn apply(ctx: &Context, scale: UiScale) {
    if ctx.options(|o| o.zoom_with_keyboard) {
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
    }
    let want = scale.factor();
    if (ctx.zoom_factor() - want).abs() > f32::EPSILON {
        ctx.set_zoom_factor(want);
    }
}
