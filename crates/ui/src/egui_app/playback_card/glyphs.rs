//! The playback card's glyph buttons (#5506): back, play, pause, forward
//! and stop, painted from the theme's tokens. No icon file: each mark is
//! a few painted shapes, so the card needs no new asset. Each button
//! keeps its word as its AccessKit name ("Play", "Previous op", ...), so
//! a test and a screen reader find it by the same name as before.
//! Provenance: our own painted marks; nothing from vendor material.

use egui::{Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2};

use crate::egui_app::theme::{self, Tokens};

/// The play button's edge, as a share over the control height: the main
/// control is the largest, as in the revD card.
pub(crate) const PLAY_SCALE: f32 = 1.5;
/// The mark's share of the button's edge.
const MARK_SHARE: f32 = 0.42;
/// The share of a disabled mark's ink.
const DIM: f32 = 0.45;

/// The mark that a button paints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    Back,
    Forward,
    Play,
    Pause,
    Stop,
}

/// The edge of a plain glyph button, and of the filled main button.
#[must_use]
pub(crate) fn edge(pal: &Tokens, filled: bool) -> f32 {
    if filled { pal.control_height * PLAY_SCALE } else { pal.control_height }
}

/// One glyph button. `filled` paints the accent disc of the main control.
/// A button that is not `live` is disabled: it still shows its tip.
pub(crate) fn button(ui: &mut Ui, glyph: Glyph, label: &str, tip: &str, live: bool, filled: bool) -> Response {
    let pal = theme::current();
    let side = edge(&pal, filled);
    let resp = ui.add_enabled_ui(live, |ui| ui.allocate_exact_size(Vec2::splat(side), Sense::click()).1).inner;
    resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, live, label));
    if ui.is_rect_visible(resp.rect) {
        paint(ui, &resp, glyph, filled, live, &pal);
    }
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_description(tip));
    resp.on_hover_text(tip).on_disabled_hover_text(tip)
}

fn paint(ui: &Ui, resp: &Response, glyph: Glyph, filled: bool, live: bool, pal: &Tokens) {
    let rect = resp.rect;
    let painter = ui.painter();
    let ink = if filled {
        let fill = if resp.hovered() && live { pal.accent_hover } else { pal.accent_fill() };
        painter.circle_filled(rect.center(), rect.width() / 2.0, if live { fill } else { fill.gamma_multiply(DIM) });
        theme::on_accent(pal)
    } else {
        if resp.hovered() && live {
            painter.rect_filled(rect, pal.radius_widget, pal.field_hover);
        }
        if live { pal.text } else { pal.text.gamma_multiply(DIM) }
    };
    let m = Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * MARK_SHARE));
    for shape in marks(glyph, m, ink) {
        painter.add(shape);
    }
}

/// The shapes of one mark inside `m`. Pure, so the shapes stay testable.
#[must_use]
pub(crate) fn marks(glyph: Glyph, m: Rect, ink: Color32) -> Vec<Shape> {
    let tri = |pts: Vec<Pos2>| Shape::convex_polygon(pts, ink, Stroke::NONE);
    let bar = m.width() / 4.0;
    match glyph {
        // The triangle's centre of area sits a little right of its box's.
        Glyph::Play => {
            let s = m.width() / 8.0;
            vec![tri(vec![pos2(m.left() + s, m.top()), pos2(m.right() + s, m.center().y), pos2(m.left() + s, m.bottom())])]
        }
        Glyph::Pause => vec![
            Shape::rect_filled(Rect::from_min_size(m.min, Vec2::new(bar * 1.2, m.height())), 0.0, ink),
            Shape::rect_filled(Rect::from_min_size(pos2(m.right() - bar * 1.2, m.top()), Vec2::new(bar * 1.2, m.height())), 0.0, ink),
        ],
        Glyph::Back => vec![
            Shape::rect_filled(Rect::from_min_size(m.min, Vec2::new(bar, m.height())), 0.0, ink),
            tri(vec![pos2(m.right(), m.top()), pos2(m.right(), m.bottom()), pos2(m.left() + bar, m.center().y)]),
        ],
        Glyph::Forward => vec![
            tri(vec![pos2(m.left(), m.top()), pos2(m.right() - bar, m.center().y), pos2(m.left(), m.bottom())]),
            Shape::rect_filled(Rect::from_min_size(pos2(m.right() - bar, m.top()), Vec2::new(bar, m.height())), 0.0, ink),
        ],
        Glyph::Stop => vec![Shape::rect_filled(m.shrink(m.width() / 8.0), 0.0, ink)],
    }
}
