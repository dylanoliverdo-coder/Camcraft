//! The ribbon's Theme door (#441) on SolidCraft's kit menu popup (#5959,
//! #5957): the same rows as View > Theme (the switcher rows, "More
//! themes…", the colour-vision modes), hung under the door's button. The kit
//! gives the keys (arrows, Home, End, Enter, Escape), the placement and the
//! outside-press close. A pick queues the same command as before; the
//! door's open state is view state.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no HSMWorks material.

use egui::{Rect, Ui};
use solidcraft_ui_kit::{Menu, MenuAnchor};

use crate::state::State;

use super::menu_rows::Rows;
use super::view_menus;

/// Draw the door's list when it is open, under `button`. A door whose
/// button is gone closes itself. Called once each frame, open or not.
pub(super) fn draw(ui: &mut Ui, state: &mut State, id: egui::Id, button: Option<Rect>, strip: Rect) {
    let ctx = ui.ctx().clone();
    let was = ctx.data(|d| d.get_temp::<bool>(id.with("open"))).unwrap_or(false);
    let shown = state.ribbon_theme_open && button.is_some();
    ctx.data_mut(|d| d.insert_temp(id.with("open"), shown));
    let Some(button) = button.filter(|_| shown) else {
        if state.ribbon_theme_open {
            diag_warn!("ribbon: closing a theme list whose button is gone");
            state.ribbon_theme_open = false;
        }
        Menu::dismiss(&ctx, id);
        return;
    };
    let mut rows = Rows::default();
    let items = view_menus::theme(&mut rows, state);
    // The popup may grow below the ribbon strip, down the window.
    let bounds = ctx.content_rect().intersect(Rect::everything_below(strip.top()));
    let out = Menu::popup_with_bounds(&ctx, id, MenuAnchor::Rect(button), &items, !was, bounds);
    if out.close || out.picked.is_some() {
        state.ribbon_theme_open = false;
    }
    rows.run(ui, state, &out);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1431, #5957: in the browser build the Browse row is off and says
    /// why on hover (the kit shows the row's tip); the other rows stay on.
    #[test]
    fn browse_is_off_in_the_browser_with_its_reason() {
        for browser in [true, false] {
            let mut state = State::new();
            state.browser_build = browser;
            let items = view_menus::theme(&mut Rows::default(), &state);
            let browse = items.iter().find(|i| i.label == "Browse\u{2026}").expect("the Browse row");
            assert_eq!(browse.enabled, !browser);
            let tip = browser.then(|| crate::browser_files::NEEDS_PICKER.to_owned());
            assert_eq!(browse.tip, tip);
            let light = items.iter().find(|i| i.label == "Light").expect("the Light row");
            assert!(light.enabled, "a theme row stays on");
        }
    }
}
