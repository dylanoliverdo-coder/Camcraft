//! The header of a fold group, on the operation page (#5502, its groups are
//! in `table`) and on the Setup home - a rule above, the kit's disclosure
//! chevron, the title, a warn glyph when the group has a problem, and the
//! one-line summary at the right, also while the group is open.
//! The header is chrome (custom paint); the rows inside a group go
//! through the form helpers.
//!
//! Provenance: our own code; no HSMWorks material involved.

use egui::{Align2, FontId, Sense, Ui, Vec2};

use super::super::theme::Tokens;

/// The size of the title and of the summary, in points.
const TITLE_PT: f32 = 13.0;
const SUMMARY_PT: f32 = 11.5;

/// The checklist mark before the title of a Setup home group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum Check {
    /// The fact is set.
    Set,
    /// Not set yet.
    Open,
    /// An Issues row points here.
    Issue,
    /// The page says something about the group that is no Issues row: a warning, a
    /// refusal of the post, a note.
    Look,
    /// Optional, and empty.
    None,
}

impl Check {
    /// What the mark says, for its hover and for a screen reader.
    pub(in crate::egui_app) fn words(self) -> &'static str {
        match self {
            Check::Set => "set",
            Check::Open => "not set yet",
            Check::Issue => "see Issues",
            Check::Look => "needs a look",
            Check::None => "none, optional",
        }
    }
}

/// Paint `check` in the slot at `center`: plain strokes, as the kit keeps the
/// glyphs of its `check_status_line` private.
fn paint_check(painter: &egui::Painter, center: egui::Pos2, check: Check, pal: &Tokens, warn: egui::Color32) {
    let t = solidcraft_theme::Tokens::get();
    let r = t.space_4;
    let at = |x: f32, y: f32| egui::pos2(center.x + x * r, center.y + y * r);
    match check {
        Check::Set => {
            painter.add(egui::Shape::line(vec![at(-1.0, 0.1), at(-0.25, 0.8), at(1.1, -0.9)], egui::Stroke::new(t.space_2, t.form_success)));
        }
        Check::Open => {
            painter.circle_stroke(center, r, egui::Stroke::new(1.5, pal.text_dim));
        }
        Check::Issue | Check::Look => {
            painter.text(center, Align2::CENTER_CENTER, "!", FontId::proportional(t.font_subtitle), warn);
        }
        Check::None => {
            painter.line_segment([at(-1.0, 0.0), at(1.0, 0.0)], egui::Stroke::new(1.5, pal.text_dim));
        }
    }
}

/// What a group header shows besides its title and summary.
pub(in crate::egui_app) struct Marks<'a> {
    /// The reason of the group's problem.
    pub warn: Option<&'a str>,
    /// The group holds the field that fixes an issue.
    pub field: bool,
    /// The checklist mark (the Setup home only).
    pub check: Option<Check>,
}

/// One group header. `marks.warn` is the reason of the group's problem (a warn
/// glyph with that hover); `marks.field` puts the kit's attention dot after the
/// title (the group holds the field that fixes an issue). Returns the header's response (a click folds
/// or opens it).
pub(in crate::egui_app) fn header(ui: &mut Ui, pal: &Tokens, warn_ink: egui::Color32, title: &str, summary: &str, marks: &Marks<'_>, open: bool) -> egui::Response {
    let h = pal.row_height.max(ui.spacing().interact_size.y);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let painter = ui.painter_at(rect.expand2(Vec2::new(0.0, 1.0)));
    painter.hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, pal.border));
    let ink = if resp.hovered() { pal.text } else { pal.text_dim };
    super::super::icons::ensure_kit_icons();
    let chevron = egui::pos2(rect.left() + 8.0, rect.center().y);
    solidcraft_ui_kit::disclosure(&painter, chevron, open, ink);
    let font = solidcraft_ui_kit::type_face::semibold(TITLE_PT);
    let mut title_x = rect.left() + 18.0;
    if let Some(check) = marks.check {
        paint_check(&painter, egui::pos2(title_x + 5.0, rect.center().y), check, pal, warn_ink);
        title_x += 16.0;
    }
    let title_rect = painter.text(egui::pos2(title_x, rect.center().y), Align2::LEFT_CENTER, title, font.clone(), pal.text);
    let mut left = title_rect.right() + 6.0;
    if let Some(why) = marks.warn {
        let g = painter.text(egui::pos2(left, rect.center().y), Align2::LEFT_CENTER, "\u{26A0}", font.clone(), warn_ink);
        left = g.right() + 6.0;
        let hit = egui::Rect::from_min_max(egui::pos2(g.left(), rect.top()), egui::pos2(g.right(), rect.bottom()));
        let r = ui.interact(hit, ui.scope_id().with(("op_group_warn", title)), Sense::hover());
        r.on_hover_text(why);
    }
    if marks.field {
        // The kit puts the dot in the top right corner of its target.
        let inset = solidcraft_theme::Tokens::get().space_3;
        let dot = egui::pos2(left + 4.0, rect.center().y);
        let target = egui::Rect::from_min_max(egui::pos2(left, dot.y - inset), egui::pos2(dot.x + inset, dot.y + inset));
        solidcraft_ui_kit::attention_mark(&painter, target, None);
        left = dot.x + 10.0;
    }
    let mut cut = None;
    if !summary.is_empty() {
        let room = (rect.right() - 4.0 - left).max(0.0);
        let mut job = egui::text::LayoutJob::single_section(summary.to_owned(), egui::TextFormat::simple(FontId::proportional(SUMMARY_PT), pal.text_dim));
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        // The end of a long line is on the hover.
        cut = galley.elided.then(|| format!("{summary}\n"));
        let pos = egui::pos2(rect.right() - 4.0 - galley.size().x, rect.center().y - galley.size().y * 0.5);
        painter.galley(pos, galley, pal.text_dim);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let summary = match marks.check {
        Some(check) => format!("{} \u{b7} {summary}", check.words()),
        None => summary.to_owned(),
    };
    ui.ctx().accesskit_node_builder(resp.id, |b| {
        b.set_expanded(open);
        b.set_description(summary);
    });
    let verb = if open { "fold" } else { "open" };
    let cut = cut.unwrap_or_default();
    resp.on_hover_text(match marks.check {
        Some(check) => format!("{cut}{title}: {} - {verb}", check.words()),
        None => format!("{cut}{verb} {title}"),
    })
}
