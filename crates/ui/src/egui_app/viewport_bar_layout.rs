//! The pill's layout, split from viewport_bar.rs (the 400-line law): pure
//! arithmetic on the pane rect for a toolbar of `n` buttons (#5892).
//! Provenance: our own layout of our own bar; no vendor material.

use super::*;

/// The full pill's width with `n` toolbar buttons after the Display button
/// (#5892: the person chooses `n`).
#[must_use]
pub(crate) const fn full_w_for(n: usize) -> f32 {
    DISPLAY_W + n as f32 * (NAV_PX + NAV_GAP) + 2.0 * PAD
}

/// `bar_width` for `n` toolbar buttons: full when it fits with a side room,
/// else compact.
#[must_use]
pub(crate) fn bar_width_for(pane_w: f32, n: usize) -> f32 {
    let full = full_w_for(n);
    if pane_w >= full + ROOM_BESIDE { full } else { COMPACT_W }
}

/// True when the pill has shrunk to the Display button: the
/// toolbar's buttons (the default set) are rows of the Display menu then.
#[cfg(test)]
#[must_use]
pub(crate) fn is_compact(pane: egui::Rect) -> bool {
    is_compact_for(pane, crate::egui_app::viewport_toolbar::DEFAULT.len())
}

/// `is_compact` for `n` toolbar buttons.
#[must_use]
pub(crate) fn is_compact_for(pane: egui::Rect, n: usize) -> bool {
    bar_width_for(pane.width(), n) < full_w_for(n)
}

/// The ribbon: centred on the pane's width, resting on its bottom edge at
/// the same margin as before. Floats over the 3D view (#1198, maintainer:
/// "bottom-center floating ontop of the 3D viewer").
#[cfg(test)]
#[must_use]
pub(crate) fn bar_rect(pane: egui::Rect) -> egui::Rect {
    bar_rect_for(pane, crate::egui_app::viewport_toolbar::DEFAULT.len())
}

/// `bar_rect` for `n` toolbar buttons.
#[must_use]
pub(crate) fn bar_rect_for(pane: egui::Rect, n: usize) -> egui::Rect {
    let w = bar_width_for(pane.width(), n);
    let min = egui::pos2(pane.center().x - w * 0.5, pane.max.y - BOTTOM_MARGIN - BAR_H);
    egui::Rect::from_min_size(min, egui::vec2(w, BAR_H))
}

/// The full rounded overlay rect: `bar_rect(pane)` at rest, extended
/// upward by the Move / Rotate controls row when either mode is active.
#[must_use]
pub(crate) fn panel_rect(pane: egui::Rect, expanded: bool) -> egui::Rect {
    panel_rect_for(pane, expanded, crate::egui_app::viewport_toolbar::DEFAULT.len())
}

/// `panel_rect` for `n` toolbar buttons.
#[must_use]
pub(crate) fn panel_rect_for(pane: egui::Rect, expanded: bool, n: usize) -> egui::Rect {
    let base = bar_rect_for(pane, n);
    if !expanded {
        return base;
    }
    // The controls row is wider than the pill: the panel grows to it,
    // centred, and never past the pane.
    let w = CTRL_W.min(pane.width() - 2.0 * PAD).max(base.width());
    let (x0, x1) = (base.center().x - w * 0.5, base.center().x + w * 0.5);
    egui::Rect::from_min_max(egui::pos2(x0, base.min.y - CTRL_H - ROW_GAP), egui::pos2(x1, base.max.y))
}

/// The inner strip inside an expanded bar that holds the axis, typed
/// value and snap step controls.
#[must_use]
pub(crate) fn controls_rect(panel: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(panel.min.x + PAD, panel.min.y + PAD),
        egui::vec2((panel.width() - 2.0 * PAD).max(1.0), CTRL_H),
    )
}

/// Each shown button's rect inside the ribbon, left to right: the five
/// of `PILL_NAVS`, or the Display button alone on a compact pill.
#[cfg(test)]
#[must_use]
pub(crate) fn buttons(bar: egui::Rect) -> Vec<(Nav, egui::Rect)> {
    buttons_for(bar, &crate::egui_app::viewport_toolbar::DEFAULT)
}

/// `buttons` for the person's toolbar `items` (#5892): the Display button,
/// then the items in order; a compact pill shows the Display button alone.
#[must_use]
pub(crate) fn buttons_for(bar: egui::Rect, items: &[Nav]) -> Vec<(Nav, egui::Rect)> {
    let mut x = bar.min.x + PAD;
    let full = bar.width() >= full_w_for(items.len()) - 1e-3;
    let shown = std::iter::once(Nav::Display).chain(items.iter().copied().take_while(|_| full));
    shown
        .map(|kind| {
            let w = if kind == Nav::Display { DISPLAY_W } else { NAV_PX };
            let r = egui::Rect::from_min_size(egui::pos2(x, bar.min.y + PAD), egui::vec2(w, NAV_PX));
            x += w + NAV_GAP;
            (kind, r)
        })
        .collect()
}
