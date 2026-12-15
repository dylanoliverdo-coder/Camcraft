//! #5960: what CamCraft's tables share around the SolidCraft kit table
//! (`table_custom`): a row that takes the keyboard or an AccessKit
//! scroll-into-view asks the kit to reveal it, and a fixed column is as
//! wide as its widest cell text.
//! Provenance: our own glue over the SolidCraft kit's table; no HSMWorks
//! material involved.

use egui::Ui;

/// Draw a cell's widget; note when it took the keyboard or got an
/// AccessKit scroll-into-view. The kit table's own scroll area takes that
/// scroll target, so the row then asks the kit to reveal it
/// (`Table::reveal_row`), which reaches the enclosing area. egui consumes
/// the request when the widget is made, so it is read first, by the
/// widget's id.
pub(crate) fn revealed(ui: &mut Ui, reveal: &mut bool, draw: impl FnOnce(&mut Ui) -> egui::Response) -> egui::Response {
    let id = ui.next_auto_id();
    let asked = ui.input(|i| i.has_accesskit_action_request(id, egui::accesskit::Action::ScrollIntoView));
    let response = draw(ui);
    *reveal |= asked || response.gained_focus();
    response
}

/// The kit's cell faces (`Text::Cell`, `Text::MonoCell`), for measuring
/// a column.
#[derive(Clone, Copy)]
pub(crate) enum Face {
    Cell,
    Mono,
}

/// The room of a fixed column: its widest text in the kit's cell `face`.
pub(crate) fn cell_width<'a>(ui: &Ui, texts: impl IntoIterator<Item = &'a str>, face: Face) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    let font = match face {
        Face::Cell => egui::FontId::proportional(t.font_label),
        Face::Mono => egui::FontId::monospace(t.font_body),
    };
    let widest = texts
        .into_iter()
        .map(|s| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), t.form_ink).size().x)
        .fold(0.0_f32, f32::max);
    (widest + t.space_4).ceil()
}

/// The room of a column that holds one kit `Small` button named `label`.
pub(crate) fn button_width(ui: &Ui, label: &str) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    let font = egui::TextStyle::Small.resolve(ui.style());
    let text = ui.painter().layout_no_wrap(label.to_owned(), font, t.form_ink).size().x;
    (text + ui.spacing().button_padding.x * 2.0 + t.space_4).ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each face measures in its own font: the monospaced face gives a
    /// narrow letter a full cell, and the widest text sets the room.
    #[test]
    fn each_face_measures_in_its_own_font_and_the_widest_text_wins() {
        let got = std::cell::Cell::new((0.0_f32, 0.0_f32, 0.0_f32));
        let mut h = egui_kittest::Harness::new_ui(|ui| {
            let cell = cell_width(ui, ["iiii"], Face::Cell);
            let mono = cell_width(ui, ["iiii"], Face::Mono);
            got.set((cell, mono, cell_width(ui, ["i", "iiii"], Face::Cell)));
        });
        h.run();
        let (cell, mono, widest) = got.get();
        assert!(mono > cell, "the mono face gives 'iiii' more room: {mono} vs {cell}");
        assert!((widest - cell).abs() < 0.01, "the widest text sets the room: {widest} vs {cell}");
    }
}
