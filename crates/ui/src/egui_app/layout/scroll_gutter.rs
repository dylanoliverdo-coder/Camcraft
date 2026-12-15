//! The gap that a vertical scroll area keeps on its right (#3384, #3390).
//!
//! Provenance: egui's floating scroll bar draws over the right edge of the
//! viewport, a solid one beside it (`style.spacing.scroll`); our own page
//! law, no other source.

use egui::Ui;

/// Stop the content of a vertical scroll area short of the scroll bar.
///
/// egui draws the bar over the viewport's right edge. A control flush right
/// in the content, such as a check box, then lies under the bar and the bar
/// takes the click. Call this first in the scroll area's closure. The width
/// never falls below `floor`.
pub(crate) fn keep_scroll_gutter(ui: &mut Ui, floor: f32) {
    let s = ui.spacing().scroll;
    // A solid bar (the workspace cards', UX review 4 Dec) takes its own
    // room beside the content: no gap to keep.
    if !s.floating {
        return;
    }
    let gutter = s.bar_inner_margin + s.bar_width + s.bar_outer_margin;
    ui.set_max_width((ui.available_width() - gutter).max(floor));
}

/// The height to keep under a page's scroll for the fixed band below it
/// (an action bar, a footer): the band's own height as the last frame
/// measured it (`note_band`), else `fallback`. The band then never falls
/// under the card's edge, however tall a refusal line in it is (UX review
/// 4 Dec, finding 1).
pub(crate) fn band_reserve(ui: &Ui, key: &str, fallback: f32) -> f32 {
    let id = egui::Id::unique(("scroll_band", key));
    ui.ctx().data(|d| d.get_temp::<f32>(id)).filter(|h| h.is_finite() && *h >= 0.0).unwrap_or(fallback)
}

/// Remember the band's `height` for the next frame's reserve, and ask for
/// that frame when it changed (a refusal line came or went).
pub(crate) fn note_band(ui: &Ui, key: &str, height: f32) {
    if !height.is_finite() {
        return;
    }
    let id = egui::Id::unique(("scroll_band", key));
    let before = ui.ctx().data(|d| d.get_temp::<f32>(id));
    if before.is_none_or(|b| (b - height).abs() > 0.5) {
        ui.ctx().data_mut(|d| d.insert_temp(id, height));
        ui.ctx().request_repaint();
    }
}
