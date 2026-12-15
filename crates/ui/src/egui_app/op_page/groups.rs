//! The fold groups of the plan-B operation page (#5502): their order and
//! titles, and the group header - a rule above, the kit's disclosure
//! chevron, the title in capitals, a warn glyph when the group has a
//! problem, and the one-line summary at the right while it is folded.
//! The header is chrome (custom paint); the rows inside a group go
//! through the form helpers.
//!
//! Provenance: our own code; no HSMWorks material involved.

use egui::{Align2, FontId, Sense, Ui, Vec2};

use super::super::op_tabs::{SEC_ACCURACY, SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use super::super::theme::Tokens;

/// The groups in program order: section id and title.
pub(crate) const GROUPS: [(usize, &str); 6] = [
    (SEC_FEEDS, "Tool and cutting data"),
    (SEC_GEO, "Geometry"),
    (SEC_HEIGHTS, "Heights"),
    (SEC_PASSES, "Passes"),
    (SEC_LEADS, "Lead in / Lead out"),
    (SEC_ACCURACY, "Accuracy and output"),
];

/// One group header. `warn` is the reason of the group's problem (a warn
/// glyph with that hover). Returns the header's response (a click folds
/// or opens it).
pub(super) fn header(ui: &mut Ui, pal: &Tokens, warn_ink: egui::Color32, title: &str, summary: &str, warn: Option<&str>, open: bool) -> egui::Response {
    let h = pal.row_height.max(ui.spacing().interact_size.y);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let painter = ui.painter_at(rect.expand2(Vec2::new(0.0, 1.0)));
    painter.hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, pal.border));
    let ink = if resp.hovered() { pal.text } else { pal.text_dim };
    super::super::icons::ensure_kit_icons();
    let chevron = egui::pos2(rect.left() + 8.0, rect.center().y);
    solidcraft_ui_kit::disclosure(&painter, chevron, open, ink);
    let font = FontId::proportional(pal.font_caption);
    let title_rect = painter.text(egui::pos2(rect.left() + 18.0, rect.center().y), Align2::LEFT_CENTER, title.to_uppercase(), font.clone(), ink);
    let mut left = title_rect.right() + 6.0;
    if let Some(why) = warn {
        let g = painter.text(egui::pos2(left, rect.center().y), Align2::LEFT_CENTER, "\u{26A0}", font.clone(), warn_ink);
        left = g.right() + 6.0;
        let hit = egui::Rect::from_min_max(egui::pos2(g.left(), rect.top()), egui::pos2(g.right(), rect.bottom()));
        let r = ui.interact(hit, ui.scope_id().with(("op_group_warn", title)), Sense::hover());
        r.on_hover_text(why);
    }
    if !open && !summary.is_empty() {
        let room = (rect.right() - 4.0 - left).max(0.0);
        let mut job = egui::text::LayoutJob::single_section(summary.to_owned(), egui::TextFormat::simple(font, pal.text_dim));
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let pos = egui::pos2(rect.right() - 4.0 - galley.size().x, rect.center().y - galley.size().y * 0.5);
        painter.galley(pos, galley, pal.text_dim);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let summary = summary.to_owned();
    ui.ctx().accesskit_node_builder(resp.id, |b| {
        b.set_expanded(open);
        b.set_description(summary);
    });
    resp.on_hover_text(if open { format!("fold {title}") } else { format!("open {title}") })
}
