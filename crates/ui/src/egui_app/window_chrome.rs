//! A floating window's own title row (#698): a collapse arrow, the title
//! and a close button whose hover reads like the OS window's caption
//! buttons - a theme-grey fill behind the arrow, a red fill and a white
//! cross behind close. egui's built-in title bar paints those glyphs bare
//! (no hover fill), so on the light theme a hovered glyph only changed
//! ink; a window that wants the caption look turns `title_bar(false)`
//! and draws this row as its first content.
//!
//! Provenance: our own; the caption-button hover convention (neutral fill,
//! red close) is the common desktop one. No vendor material consulted.

use egui::{Align, Id, Layout, Rect, Response, RichText, Sense, Stroke, Ui, WidgetInfo, Role, vec2};

use super::theme;

/// Whether the window `id` is collapsed (kept in egui memory, like the
/// built-in title bar's own collapse state).
#[must_use]
pub fn collapsed(ui: &Ui, id: Id) -> bool {
    ui.ctx().data(|d| d.get_temp::<bool>(id.with("collapsed"))).unwrap_or(false)
}

/// One caption button: the hover fill first, then the glyph on top.
fn caption(ui: &mut Ui, close: bool, label: &str, glyph: impl FnOnce(&Ui, Rect, Stroke)) -> Response {
    let h = ui.spacing().interact_size.y;
    let (rect, resp) = ui.allocate_exact_size(vec2(h * 1.3, h), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let mut ink = ui.visuals().text_color();
    if resp.hovered() {
        // The desktop caption-close red and its white cross (#1120: tokens).
        let t = theme::current();
        let fill = if close { t.close_hover } else { t.field_hover };
        ui.painter().rect_filled(rect, 2.0, fill);
        if close {
            ink = t.close_ink;
        }
    }
    let side = h * 0.42;
    glyph(ui, Rect::from_center_size(rect.center(), vec2(side, side)), Stroke::new(1.3, ink));
    resp
}

/// The title row: arrow (toggles collapse), title, close (clears `open`).
/// Returns whether the window is collapsed after this frame's clicks.
pub fn title_row(ui: &mut Ui, id: Id, title: &str, open: &mut bool) -> bool {
    let mut folded = collapsed(ui, id);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let arrow = caption(ui, false, if folded { "Expand window" } else { "Collapse window" }, |ui, r, s| {
            let pts = if folded {
                vec![r.left_top(), r.right_center(), r.left_bottom()]
            } else {
                vec![r.left_top(), r.right_top(), r.center_bottom()]
            };
            ui.painter().add(egui::Shape::convex_polygon(pts, s.color, Stroke::NONE));
        });
        if arrow.clicked() {
            folded = !folded;
            ui.ctx().data_mut(|d| d.insert_temp(id.with("collapsed"), folded));
        }
        ui.label(RichText::new(title).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = caption(ui, true, "Close window", |ui, r, s| {
                ui.painter().line_segment([r.left_top(), r.right_bottom()], s);
                ui.painter().line_segment([r.right_top(), r.left_bottom()], s);
            });
            if close.clicked() {
                *open = false;
            }
        });
    });
    folded
}

/// The one frame of every floating window and dialog (#4797): the theme's
/// window fill, hairline stroke, corner radius and window shadow, as set in
/// the visuals. A window that needs other margins changes only those.
pub fn frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::window(&ctx.global_style())
}

/// The one way to start a floating window (#4797): `egui::Window` with the
/// shared [`frame`]. Every window in the UI is built here, so a change to
/// the frame, shadow or title look is made in one place. The caller adds
/// id, size, `open` and its title-bar choice (egui's own bar, or
/// [`title_row`]).
pub fn window<'a>(ctx: &egui::Context, title: impl Into<egui::WidgetText>) -> egui::Window<'a> {
    egui::Window::new(title).frame(frame(ctx))
}

/// The one way to start a modal prompt (#4815): `egui::Modal` with the
/// shared [`frame`], so a prompt has the same fill, hairline, radius and
/// shadow as a window. The backdrop, focus trap and Escape handling stay
/// egui's own.
pub fn modal(ctx: &egui::Context, id: Id) -> egui::Modal {
    egui::Modal::new(id).frame(frame(ctx))
}
