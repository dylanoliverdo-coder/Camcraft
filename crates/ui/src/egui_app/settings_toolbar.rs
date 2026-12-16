//! #5892: the Settings page of the floating viewport toolbar: the buttons on
//! it in order (move left, move right, remove), the buttons that can be
//! added; Restore page defaults brings back the default buttons. Every edit is a per-user preference
//! (`viewport_toolbar`), kept in `prefs.json`; none is a document command.
//! #5957: the two blocks are the kit's settings blocks and the buttons are
//! the kit's buttons, so the kit's search finds and follows them.
//!
//! Provenance: our own page for issue #5892; no vendor material.

use solidcraft_ui_kit::{Button, button};

use super::settings_rows::block;
use super::viewport_bar::{Nav, label};
use super::viewport_toolbar as bar;
use crate::state::State;

/// The page's lead line.
pub(crate) const INTRO: &str = "The buttons of the floating toolbar at the bottom of the 3D view. \
Right-click the toolbar to come here.";
pub(crate) const LEFT: &str = "Left";
pub(crate) const RIGHT: &str = "Right";
pub(crate) const REMOVE: &str = "Remove";
/// The two blocks of the page (and what the search finds them by).
const ON_BAR: &str = "On the toolbar";
const ADD: &str = "Add a button";

/// One edit the page asks for, applied after the rows are drawn.
enum Edit {
    Shift(Nav, isize),
    Remove(Nav),
    Add(Nav),
}

/// Draw the page.
pub(crate) fn draw(ui: &mut egui::Ui, state: &mut State) {
    ui.label(INTRO);
    ui.add_space(4.0);
    let items = bar::items(state);
    let mut edit = None;
    let help = "The order is the order on the toolbar, from the left.";
    block(ui, ON_BAR, Some(help), |ui| {
        for (i, &kind) in items.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(label(kind));
                if i > 0 && button(ui, LEFT, Button::Small).clicked() {
                    edit = Some(Edit::Shift(kind, -1));
                }
                if i + 1 < items.len() && button(ui, RIGHT, Button::Small).clicked() {
                    edit = Some(Edit::Shift(kind, 1));
                }
                if button(ui, REMOVE, Button::Small).clicked() {
                    edit = Some(Edit::Remove(kind));
                }
            });
        }
        if items.is_empty() {
            ui.label("No buttons: only the Display button stays.");
        }
    });
    ui.add_space(4.0);
    let room = items.len() < bar::MAX_ITEMS;
    let help = "A button that is not on the toolbar yet. Pick it to add it at the end.";
    block(ui, ADD, Some(help), |ui| {
        ui.horizontal_wrapped(|ui| {
            for kind in bar::CATALOGUE.into_iter().filter(|k| !items.contains(k)) {
                if button(ui, label(kind), Button::Enabled(room)).clicked() {
                    edit = Some(Edit::Add(kind));
                }
            }
        });
        if !room {
            ui.label(format!("The toolbar holds {} buttons: remove one to add another.", bar::MAX_ITEMS));
        }
    });
    match edit {
        Some(Edit::Shift(kind, by)) => bar::shift(state, kind, by),
        Some(Edit::Remove(kind)) => bar::remove(state, kind),
        Some(Edit::Add(kind)) => bar::add(state, kind),
        None => {}
    }
}
