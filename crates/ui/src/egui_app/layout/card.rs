//! The compact card of the operation pages: every row has one narrow label
//! column, the field or the dropdown takes the rest, and the rows are lower.
//! It only sets the column and the row height of the seam's own kit rows
//! (`form`, `kit_row`, `kit_fill`); no row draws anything of its own here.
//! Provenance: our own layout rules over the SolidCraft kit's tokens and
//! egui's documented ui stack; no vendor material.

use egui::{Align, Layout, Ui, UiBuilder, UiStackInfo, Vec2};

/// The label column, in points.
const LABEL_W: f32 = 100.0;
/// The height of a row's controls, and the gap to the next row.
const ROW_H: f32 = 22.0;
const ROW_GAP: f32 = 2.0;
/// The mark of a card in egui's ui stack. A popup is an area of its own, so
/// a menu that opens from a card is no card.
const TAG: &str = "camcraft.card";
/// The mark of a row that holds several controls.
const SEVERAL: &str = "camcraft.card.several";

/// Draw `add` as a compact card.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut t = solidcraft_theme::Tokens::get();
    t.control_height = ROW_H;
    let _tokens = solidcraft_theme::scoped_panel_tokens(t);
    let info = UiStackInfo::default().with_tag(TAG);
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        ui.spacing_mut().interact_size.y = ROW_H;
        // Its first note is no help of the row above the card.
        super::end_rows(ui);
        add(ui)
    })
    .inner
}

/// Whether the rows drawn now belong to a card.
#[must_use]
pub fn in_card(ui: &Ui) -> bool {
    ui.stack().iter().any(|s| s.tags().contains(TAG))
}

/// Draw `add` as a row of several controls: a dropdown there keeps its own
/// width, so the field beside it has its room.
pub(super) fn several<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let info = UiStackInfo::default().with_tag(SEVERAL);
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), add).inner
}

/// Whether a dropdown drawn now fills the field column.
pub(super) fn fills(ui: &Ui) -> bool {
    in_card(ui) && !ui.stack().iter().any(|s| s.tags().contains(SEVERAL))
}

/// How a number stands in its field: at the left, half way up, in a card, also
/// where the ui draws downward. Elsewhere it is `other`.
pub fn number_layout(ui: &Ui, other: Layout) -> Layout {
    if in_card(ui) { Layout::left_to_right(Align::Center).with_main_align(Align::Min).with_main_justify(true).with_cross_justify(true) } else { other }
}

/// The size of a number field that fills the rest of a card's row but for
/// `after` points, which a control of the same row takes. `None` elsewhere.
pub fn number_size(ui: &Ui, after: f32) -> Option<Vec2> {
    in_card(ui).then(|| Vec2::new((ui.available_width() - after).max(super::kit_fill::FIELD_MIN_W), ui.spacing().interact_size.y))
}

/// The label column of a card's row `label`, where the row alone would take
/// `wide`: narrow, but never so narrow that it cuts a label that fits in
/// `wide`. Outside a card it is `wide`.
pub(super) fn label_width(ui: &Ui, label: &str, wide: f32) -> f32 {
    if !in_card(ui) {
        return wide;
    }
    let t = solidcraft_theme::Tokens::get();
    let text = solidcraft_ui_text::tr_label(label).to_owned();
    let words = ui.painter().layout_no_wrap(text, egui::FontId::proportional(t.font_label), t.dialog_label).size().x;
    LABEL_W.max(words.ceil() + 1.0).min(wide)
}
