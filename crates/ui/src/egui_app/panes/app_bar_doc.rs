//! The application bar's own pieces (#5232): the quick actions Save, Undo
//! and Redo in the slots that the kit leaves for them, and the one
//! document tab. Split from `app_bar.rs` (the 400-line law).
//!
//! The quick actions draw CamCraft's glyphs from `assets/ui/` (the
//! ribbon's Save, Undo and Redo PNGs) and run the ribbon's command path.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no vendor material.

use egui::{Button, Color32, CornerRadius, FontId, Image, Pos2, Rect, RichText, Sense, Ui, Vec2};

use crate::egui_app::icons::{Icon, IconSet};
use crate::egui_app::theme::{self, Tokens};
use crate::state::State;

use super::cmd::{Cmd, tip_of};
use super::gates::{disabled_reason, enabled};
use super::run::run_direct;

/// One quick action: its command, its AccessKit name, its glyph and its text when the glyph is not loaded.
pub(in crate::egui_app) struct Quick {
    pub(in crate::egui_app) cmd: Cmd,
    pub(in crate::egui_app) name: &'static str,
    icon: Icon,
    short: &'static str,
}

/// The bar's quick actions, in bar order. The names differ from the
/// ribbon cells ("Save", "Undo", "Redo"), so that each name finds one
/// button.
pub(in crate::egui_app) static QUICK: [Quick; 3] = [
    Quick { cmd: Cmd::Save, name: "Quick Save", icon: Icon::Save, short: "S" },
    Quick { cmd: Cmd::Undo, name: "Quick Undo", icon: Icon::Undo, short: "U" },
    Quick { cmd: Cmd::Redo, name: "Quick Redo", icon: Icon::Redo, short: "R" },
];

/// The document tab's widest box; a longer name is cut.
const TAB_MAX: f32 = 220.0;

/// Draw each quick action at the centre that the kit gave it. A click runs
/// `run_direct`, the path of the ribbon cell and the menu row.
pub(super) fn quick_actions(ui: &mut Ui, state: &mut State, bar: Rect, slots: &[(usize, f32)], icons: Option<&IconSet>, ink: Color32) {
    for &(i, x) in slots {
        let Some(q) = QUICK.get(i) else { continue };
        let rect = Rect::from_center_size(
            Pos2::new(x, bar.center().y),
            Vec2::new(solidcraft_ui_kit::app_bar::ITEM_HEIGHT, super::menu_bar::bar_item_h(bar.height())),
        );
        let live = enabled(q.cmd, state);
        let hover = match disabled_reason(q.cmd, state) {
            Some(why) => why.to_owned(),
            None => tip_of(q.cmd, state).split('\t').next().unwrap_or_default().to_owned(),
        };
        let button = match icons.and_then(|s| s.texture(q.icon)) {
            Some(t) => Button::image(Image::new(t).fit_to_exact_size(Vec2::splat(16.0)).tint(ink)).frame(false),
            None => Button::new(RichText::new(q.short).color(ink)).frame(false),
        };
        // A child at the slot: the button allocates nothing in the bar's
        // own ui, so the panel keeps its exact height.
        let mut slot = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        if !live {
            slot.disable();
        }
        let resp = slot.put(rect, button).on_hover_text(&hover).on_disabled_hover_text(&hover);
        ui.ctx().accesskit_node_builder(resp.id, |b| b.set_label(q.name));
        if resp.clicked() {
            run_direct(q.cmd, state);
        }
    }
}

/// The document's name as its tab shows it: the project file's name, or
/// "Untitled", with a leading `*` while it has unsaved changes.
pub(in crate::egui_app) fn document_name(state: &State) -> String {
    let file = state
        .project_path
        .as_ref()
        .and_then(|p| p.file_name())
        .map_or_else(|| "Untitled".to_owned(), |n| n.to_string_lossy().into_owned());
    if state.history.is_dirty() { format!("*{file}") } else { file }
}

/// The tab's close ×: its AccessKit name and its hover text.
pub(in crate::egui_app) const CLOSE_TAB: &str = "Close document";
/// The × box, in points.
const CLOSE_BOX: f32 = 18.0;

/// The tab's fill: the theme's active-tab ink with the bar's hover wash
/// over it, so that the chip stands out of the bar in both themes (the
/// tab ink alone is within a few levels of the bar's ground).
#[must_use]
pub(in crate::egui_app) fn tab_fill(skin: &theme::AppBar) -> Color32 {
    let (top, bottom) = (skin.hover.to_array(), skin.open.to_array());
    let keep = 255 - u16::from(top[3]);
    let mix = |t: u8, b: u8| (u16::from(t) + u16::from(b) * keep / 255).min(255) as u8;
    Color32::from_rgb(mix(top[0], bottom[0]), mix(top[1], bottom[1]), mix(top[2], bottom[2]))
}

/// A one point vertical line at `at`, between the menus and the quick actions.
pub(super) fn divider(ui: &Ui, at: Pos2, ink: Color32) {
    let half = 8.0;
    ui.painter().line_segment([Pos2::new(at.x, at.y - half), Pos2::new(at.x, at.y + half)], egui::Stroke::new(1.0, ink.gamma_multiply(0.3)));
}

/// The Home button, drawn by the app after the quick actions: it toggles
/// the Home view (the path of the kit's Home button that it replaces).
pub(super) fn home_button(ui: &mut Ui, state: &mut State, bar: Rect, x: f32, skin: &theme::AppBar) {
    let size = solidcraft_ui_kit::app_bar::ITEM_HEIGHT;
    let rect = Rect::from_center_size(Pos2::new(x, bar.center().y), Vec2::new(size, super::menu_bar::bar_item_h(bar.height())));
    let resp = ui.interact(rect, ui.scope_id().with("camcraft-app-bar-home"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, crate::egui_app::home::HOME));
    if resp.hovered() || resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, CornerRadius::same(solidcraft_ui_kit::app_bar::ITEM_RADIUS), skin.hover);
    }
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(solidcraft_ui_kit::app_bar::ITEM_ICON_SIZE));
    solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "home", skin.text);
    if resp.on_hover_text(crate::egui_app::home::HOME).clicked() {
        crate::egui_app::home::toggle(state);
    }
}

/// The × of the one tab. With one document per window, closing it is the
/// New command: a clean document becomes a new empty one, and a document
/// with unsaved changes first gets the Discard prompt (`hold_if_unsaved`).
pub(in crate::egui_app) fn close_document(state: &mut State) {
    run_direct(Cmd::New, state);
}

/// The one document tab (one project is open at a time) and its ×. The
/// tab shows the document; the × runs `close_document`.
pub(super) fn doc_tab(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    let name = document_name(state);
    let skin = theme::app_bar(pal);
    let galley = ui.painter().layout_no_wrap(name.clone(), FontId::proportional(pal.font_label), skin.text);
    // The tab takes the room that the menus leave, up to its widest box:
    // 12 points, the name, 8 points, the ×, 6 points.
    let width = (galley.size().x + 12.0 + 8.0 + CLOSE_BOX + 6.0).min(TAB_MAX).min(ui.available_width().max(24.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, super::menu_bar::bar_item_h(ui.max_rect().height())), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(5), tab_fill(&skin));
    let cross = Rect::from_center_size(Pos2::new(rect.right() - 6.0 - CLOSE_BOX / 2.0, rect.center().y), Vec2::splat(CLOSE_BOX));
    let text = Rect::from_min_max(rect.min + Vec2::new(12.0, 0.0), Pos2::new(cross.left() - 8.0, rect.bottom()));
    let at = Pos2::new(text.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().with_clip_rect(text.intersect(ui.clip_rect())).galley(at, galley, skin.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, true, &name));
    let path = state.project_path.as_ref().map_or_else(|| "Not saved yet".to_owned(), |p| p.display().to_string());
    resp.on_hover_text(path);
    if rect.width() >= CLOSE_BOX + 18.0 {
        let x = ui.interact(cross, ui.scope_id().with("camcraft-app-bar-tab-close"), Sense::click());
        x.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, CLOSE_TAB));
        if x.hovered() {
            ui.painter().rect_filled(cross, CornerRadius::same(4), skin.hover);
        }
        let glyph = Rect::from_center_size(cross.center(), Vec2::splat(12.0));
        solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "close", skin.text);
        if x.on_hover_text(CLOSE_TAB).clicked() {
            close_document(state);
        }
    }
}
