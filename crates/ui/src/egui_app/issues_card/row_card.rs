//! One row of the Issues card, as a raised card that holds its own actions
//! (the walk of 22 Dec): the cause wraps instead of being cut, the fix
//! button comes first among the actions, every action sits inside the
//! row's box, and there is no unlabelled delete (an issue goes when its
//! cause is fixed). Composed from SolidCraft kit parts: its `Container`
//! backing, `disclosure`, icon inks and labelled buttons, in the kit's
//! tokens; the kit's `report_card` paints one summary line and a
//! word-less delete, which is why this row does not use it (a kit gap).
//! Provenance: our own layout over the SolidCraft kit; no HSMWorks
//! material involved.

use egui::{Align, Layout, Sense, Ui, vec2};

/// What the row shows: its title, the line under it, the level's glyph and
/// ink, and the whole cause for the opened row.
pub(super) struct Summary<'a> {
    pub(super) title: &'a str,
    pub(super) subtitle: &'a str,
    pub(super) icon: &'a str,
    pub(super) ink: egui::Color32,
    pub(super) cause: &'a str,
}

/// What a click on the row asked for, besides its fix buttons.
#[derive(Default)]
pub(super) struct Asked {
    pub(super) report: bool,
    pub(super) copy_name: bool,
}

/// The label of the button that copies the whole cause.
pub(super) fn copy_details_label() -> &'static str {
    solidcraft_ui_text::tr_by_id("ui.crash_card.copy_details")
}

/// Draw the row. `actions` draws the fix buttons, right to left, so the
/// first one drawn is the last read; the row adds Report after them.
/// `name` is the label of the copy of the subject, `None` without one.
pub(super) fn draw(
    ui: &mut Ui,
    key: &str,
    s: &Summary<'_>,
    expanded: &mut bool,
    name: Option<&str>,
    actions: impl FnOnce(&mut Ui),
) -> (Asked, egui::Rect) {
    let t = solidcraft_theme::Tokens::get();
    let mut asked = Asked::default();
    let frame = egui::Frame::NONE
        .fill(t.card_fill)
        .stroke(t.container_border(if *expanded { t.form_primary } else { t.border }))
        .corner_radius(t.radius_lg)
        .inner_margin(egui::Margin::same(t.space_4 as i8));
    let card = solidcraft_ui_kit::Container::show_backing(ui, frame, |ui| {
        ui.set_min_width(ui.available_width().max(0.0));
        ui.push_id(key, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    asked.report = solidcraft_ui_kit::icon_label_button(ui, "Report", "bug_report", true, false)
                        .on_hover_text("Report this as a CamCraft bug")
                        .clicked();
                    actions(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| summary(ui, s, expanded));
                });
            });
            if *expanded {
                details(ui, s, name, &mut asked);
            }
        });
    });
    (asked, card.response.rect)
}

/// The disclosure, the level's tile, the title wrapped to the room left and
/// the line under it; one click target that opens and closes the row.
fn summary(ui: &mut Ui, s: &Summary<'_>, expanded: &mut bool) {
    let t = solidcraft_theme::Tokens::get();
    let room = ui.available_width().max(0.0);
    let lead = t.space_16 + t.space_8 + t.control_height + t.space_8;
    let wrap = (room - lead).max(t.control_height);
    let title = ui.painter().layout(s.title.to_owned(), solidcraft_ui_kit::type_face::semibold(t.font_label), t.form_ink, wrap);
    let sub = ui.painter().layout(s.subtitle.to_owned(), egui::FontId::proportional(t.font_small), t.form_dim, wrap);
    let text_h = title.size().y + t.space_2 + sub.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(room, text_h.max(t.control_height) + t.space_4), Sense::click());
    if response.clicked() {
        *expanded = !*expanded;
        response.request_focus();
    }
    let painter = ui.painter_at(rect);
    if *expanded || response.hovered() {
        painter.rect_filled(rect, t.control_radius, if *expanded { t.form_primary.gamma_multiply(0.10) } else { t.hover });
    }
    solidcraft_ui_kit::disclosure(&painter, egui::pos2(rect.left() + t.space_8, rect.center().y), *expanded, t.form_dim);
    let tile = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_16 + t.space_8 + t.control_height / 2.0, rect.center().y),
        vec2(t.control_height, t.control_height),
    );
    painter.rect_filled(tile, t.control_radius, t.card_fill.lerp_to_gamma(s.ink, 0.14));
    if s.icon == "warning" {
        solidcraft_ui_kit::icons::paint_danger(&painter, tile.shrink(t.space_6), s.icon, 1.0);
    } else {
        solidcraft_ui_kit::icons::paint_ink(&painter, tile.shrink(t.space_6), s.icon, s.ink);
    }
    let left = rect.left() + lead;
    let top = rect.center().y - text_h / 2.0;
    let title_h = title.size().y;
    painter.galley(egui::pos2(left, top), title, t.form_ink);
    painter.galley(egui::pos2(left, top + title_h + t.space_2), sub, t.form_dim);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, ui.is_enabled(), *expanded, s.title));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_expanded(*expanded);
        node.set_description(s.subtitle);
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// The opened row: the whole cause, selectable, and its copies.
fn details(ui: &mut Ui, s: &Summary<'_>, name: Option<&str>, asked: &mut Asked) {
    let t = solidcraft_theme::Tokens::get();
    solidcraft_ui_kit::divider(ui, "details");
    ui.add(egui::Label::new(egui::RichText::new(s.cause).size(t.font_small).color(t.form_ink)).selectable(true).wrap());
    ui.horizontal(|ui| {
        if solidcraft_ui_kit::icon_label_button(ui, copy_details_label(), "copy", true, false).clicked() {
            ui.ctx().copy_text(s.cause.to_owned());
        }
        if let Some(label) = name {
            asked.copy_name = solidcraft_ui_kit::icon_label_button(ui, label, "copy", true, false).clicked();
        }
    });
}
