//! The draw-list port, graduated from the spike. The ribbon cells left for
//! the SolidCraft kit's ribbon row (#5889) and the browser rows for the
//! kit's Browser (#5952, `browser_kit`); what stays is the shared paint
//! helpers (the full-texel uv, the AccessKit menu-item node).
//!
//! In the imgui shell these strips are one `get_window_draw_list()` call
//! per mark (ribbon.rs's `cell`, browser.rs's row loop): background rects,
//! glyphs and captions added as ink over invisible buttons. egui's answer
//! is the same division of labor - `Painter` + `Shape` for the ink,
//! `ui.interact` for the input - and this module is that port: what is
//! painted could not be done with a widget table, while every click is
//! still a real egui response with real hover/active state.
//!
//! The shapes are original marks (rectangle outlines, triangles, a
//! two-stroke eye), drawn from the geometry of what they name - not
//! adapted from any icon set, per AGENTS.md. Colours AND sizes are the
//! shared `Tokens` table (M6.1 A), so the painted strips and the widget
//! panes cannot drift apart on a retheme - or on a resize.
//!
//! Provenance: our own port, specced from imgui browser.rs/ribbon.rs
//! (our code) and the egui vendored sources.

use egui::{Pos2, Rect, Response};

/// The full-texel uv of an uploaded image.
pub(super) const UV_FULL: Rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));

/// Attach an AccessKit `MenuItem` node to a custom-painted dropdown row.
pub(super) fn menu_item(resp: &Response, label: &str, enabled: bool, checked: Option<bool>) {
    resp.widget_info(|| match checked {
        Some(on) => egui::WidgetInfo::selected(egui::Role::Button, enabled, on, label),
        None => egui::WidgetInfo::labeled(egui::Role::Button, enabled, label),
    });
    resp.ctx
        .accesskit_node_builder(resp.id, |b| b.set_role(egui::accesskit::Role::MenuItem));
}
