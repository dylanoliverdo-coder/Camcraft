//! #7549: the Navigation page of the Settings window: the mouse mapping of
//! the 3D view (`nav_presets`), with SolidCraft's list and ids, so a person
//! who uses both apps picks the same one in each. The choice is a per-user
//! preference (`mouse_mapping` in `prefs.json`), never a document command;
//! OK / Cancel / Apply hold it like every other setting (#5957).
//!
//! Provenance: our own page; the list is SolidCraft's (`nav_presets`).

use egui::Ui;

use super::layout;
use super::nav_presets::{self, NAV_PRESETS};
use super::settings_rows::row;
use crate::state::State;
use camcraft_app::prefs::{WheelPrefs, clamp_wheel_speed};

/// #7558: the wheel rows' names (and what the search finds them by).
pub(crate) const REVERSE_ZOOM: &str = "Reverse zoom direction";
pub(crate) const ZOOM_TO_CURSOR: &str = "Zoom to the cursor";
pub(crate) const WHEEL_SPEED: &str = "Mouse wheel zoom speed";
pub(crate) const SMOOTH_ZOOM: &str = "Smooth wheel zoom";

/// The row's name (and what the search finds it by).
pub(crate) const MOUSE_MAPPING: &str = "Mouse mapping";
/// The width of the dropdown, at least (it grows to its longest row).
const DROP_W: f32 = 220.0;

/// The page as the Settings window draws it (a kit settings page).
pub(crate) fn page(ui: &mut Ui, state: &mut State) {
    solidcraft_ui_kit::settings_page(ui, |ui| draw(ui, state));
}

/// Restore page defaults: the default mapping.
pub(crate) fn defaults(state: &mut State) {
    set(state, None);
    state.wheel = camcraft_app::prefs::WheelPrefs::default();
    state.persist_prefs();
}

/// Draw the page.
fn draw(ui: &mut Ui, state: &mut State) {
    let current = super::nav_input::preset_of(state);
    let help = "What the mouse buttons do in the 3D view. The same list as SolidCraft's.";
    let mut pick = current.id;
    row(ui, MOUSE_MAPPING, Some(help), |ui| {
        layout::prop_row_hint(ui, MOUSE_MAPPING, help, |ui| {
            let rows: Vec<(&'static str, String, Option<&str>)> =
                NAV_PRESETS.iter().map(|p| (p.id, p.label.to_owned(), Some(p.help))).collect();
            let r = layout::kit_choice(ui, "settings-mouse-mapping", &mut pick, &rows, DROP_W);
            layout::name_by_row(ui, r);
        });
    });
    ui.label(current.help);
    if pick != current.id {
        set(state, Some(pick));
    }
    wheel_rows(ui, state);
}

/// #7558: the four wheel rows, under the mapping. Each change is kept at once.
fn wheel_rows(ui: &mut Ui, state: &mut State) {
    let help = "Flip the zoom direction of the wheel, the pinch and the drag zoom. Off by default. Choosing the SolidWorks mapping turns it on.";
    check_row(ui, state, REVERSE_ZOOM, help, |w| &mut w.zoom_reverse);
    let help = "Zoom toward the point under the cursor. On by default. Off zooms about the centre of the view.";
    check_row(ui, state, ZOOM_TO_CURSOR, help, |w| &mut w.zoom_to_cursor);
    let help = "Multiply the zoom of each wheel notch, from 0.25x to 4.00x. The default is 1.00x.";
    row(ui, WHEEL_SPEED, Some(help), |ui| {
        layout::prop_row_hint(ui, WHEEL_SPEED, help, |ui| {
            let mut speed = state.wheel.wheel_zoom_speed;
            let range = 0.25..=4.0;
            let format = |v: f64| format!("{v:.2}×");
            let options = solidcraft_ui_kit::Slider { step: Some(0.05), format, ..Default::default() };
            let r = solidcraft_ui_kit::slider(ui, &mut speed, range, options);
            let r = layout::name_by_row(ui, r);
            if r.changed() {
                state.wheel.wheel_zoom_speed = clamp_wheel_speed(speed);
                state.persist_prefs();
            }
        });
    });
    let help = "Spread each wheel notch over the frames after it, for a smooth zoom. On by default. Off applies the notch at once.";
    check_row(ui, state, SMOOTH_ZOOM, help, |w| &mut w.smooth_wheel_zoom);
}

/// One wheel checkbox, named by its row, on the boolean that `field` names.
fn check_row(ui: &mut Ui, state: &mut State, label: &str, help: &str, field: fn(&mut WheelPrefs) -> &mut bool) {
    row(ui, label, Some(help), |ui| {
        layout::prop_row_hint(ui, label, help, |ui| {
            let mut on = *field(&mut state.wheel);
            let r = solidcraft_ui_kit::checkbox(ui, "", &mut on).on_hover_text(help);
            let r = layout::name_by_row(ui, r);
            if r.changed() {
                *field(&mut state.wheel) = on;
                state.persist_prefs();
            }
        });
    });
}

/// Keep the choice. `None` is the default mapping (Restore page defaults).
pub(crate) fn set(state: &mut State, id: Option<&str>) {
    state.mouse_mapping = id.filter(|id| nav_presets::preset(Some(id)).id == *id).map(str::to_owned);
    // #7558: the mapping sets the wheel's zoom direction when it is chosen.
    state.wheel.zoom_reverse = nav_presets::preset(state.mouse_mapping.as_deref()).reverse_wheel;
    state.persist_prefs();
}
