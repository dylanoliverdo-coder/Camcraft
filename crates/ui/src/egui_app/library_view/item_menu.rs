//! Flow v2 slice 32: the footer parts that each library window shares: one
//! row of an item menu (New…, Import…, More), shut with its reason when it
//! cannot run, and the line beside a shut primary action that says why.
//! Provenance: our own glue over the SolidCraft kit's menu rows and note
//! text (flow v2 design 2.1 and 2.3); no HSMWorks material involved.

use egui::{Align, Layout, Ui};
use solidcraft_ui_kit::{Text, text};

/// One row of an item menu. `why`: the reason that shuts it, if one does.
/// Returns whether it was picked.
pub(crate) fn entry(ui: &mut Ui, label: &str, why: Option<&str>) -> bool {
    let row = ui.add_enabled(why.is_none(), egui::Button::selectable(false, label));
    match why {
        Some(why) => row.on_disabled_hover_text(why).clicked(),
        None => row.clicked(),
    }
}

/// The line beside a shut primary action, at the right end of the footer's
/// left slot. It is drawn whole or not at all: on a narrow window the hover
/// of the action still says it.
pub(crate) fn reason(ui: &mut Ui, why: Option<&str>) {
    let Some(why) = why.filter(|w| !w.is_empty()) else { return };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.painter().layout_no_wrap(why.to_owned(), font, egui::Color32::PLACEHOLDER).size().x;
    if width + 2.0 * ui.spacing().item_spacing.x > ui.available_width() {
        return;
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| text(ui, why, Text::Inline));
}
