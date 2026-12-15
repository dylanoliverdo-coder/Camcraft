//! The app's part of the application bar (#5232): the menus after the kit's
//! File button, a divider, the quick actions, Home and the document tab, in
//! the room between File and the right controls. When the room is too small
//! the row drops its parts from the right (the tab, Home, Redo, Undo, Save,
//! then the last menus) into a "More" menu, so that each one stays reachable.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no vendor material.

use egui::{FontId, Rect, Sense, Ui, pos2};
use solidcraft_ui_kit::Menu as KitMenu;
use solidcraft_ui_kit::app_bar::{ITEM_HEIGHT, ITEM_RADIUS};

use crate::egui_app::home;
use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::{self, Tokens};
use crate::state::State;

use super::app_bar_doc::{QUICK, divider, doc_tab, home_button, quick_actions};
use super::gates::enabled;
use super::menu_bar::{MENU_GAP, MENU_PAD, MENU_TYPE, menus};
use super::menu_rows::{Act, Rows, menu_items};
use super::table::Menu;

/// The overflow button's AccessKit name.
pub(in crate::egui_app) const MORE: &str = "More";
/// The narrowest tab that is worth drawing, in points.
const TAB_MIN: f32 = 80.0;

/// The menus after the kit's File button, in bar order.
fn other_menus() -> Vec<Menu> {
    Menu::ALL.iter().copied().filter(|m| *m != Menu::File).collect()
}

/// How much of the row fits: the menus shown, the controls shown (Save,
/// Undo, Redo, Home, in that order), and whether the rest goes to "More".
fn plan(widths: &[f32], avail: f32) -> (usize, usize, bool) {
    let space = MENU_GAP - 2.0 * MENU_PAD;
    let step = ITEM_HEIGHT + 4.0;
    let lead = (MENU_GAP - MENU_PAD).max(0.0) / 2.0;
    let menus_w = |n: usize| widths.iter().take(n).sum::<f32>() + space * n.saturating_sub(1) as f32;
    let ctrl_w = |k: usize| if k == 0 { 0.0 } else { 2.0 * lead + 1.0 + step * k as f32 };
    let n_ctrl = QUICK.len() + 1;
    if menus_w(widths.len()) + ctrl_w(n_ctrl) <= avail {
        return (widths.len(), n_ctrl, false);
    }
    let budget = avail - step;
    let mut m = widths.len();
    while m > 0 && menus_w(m) > budget {
        m -= 1;
    }
    let mut c = 0;
    if m == widths.len() {
        while c < n_ctrl && menus_w(m) + ctrl_w(c + 1) <= budget {
            c += 1;
        }
    }
    (m, c, true)
}

/// Draw the row from `from` to `right` on the bar `bar`.
pub(super) fn start_row(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>, bar: Rect, from: f32, right: f32) {
    let skin = theme::app_bar(pal);
    let all = other_menus();
    let font = FontId::proportional(MENU_TYPE);
    let widths: Vec<f32> =
        all.iter().map(|m| ui.painter().layout_no_wrap(m.title().to_owned(), font.clone(), skin.text).size().x + 2.0 * MENU_PAD).collect();
    let (shown, ctrls, overflow) = plan(&widths, (right - from).max(0.0));
    let step = ITEM_HEIGHT + 4.0;
    let lead = (MENU_GAP - MENU_PAD).max(0.0) / 2.0;
    let row = |ui: &mut Ui, r: Rect| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        child
    };
    let mut x = from;
    if shown > 0 {
        let area = Rect::from_min_max(pos2(from, bar.top()), pos2(right, bar.bottom()));
        x = menus(&mut row(ui, area), state, pal, &all[..shown]);
    }
    if ctrls > 0 {
        divider(ui, pos2(x + lead, bar.center().y), skin.text);
        x += 2.0 * lead + 1.0;
        let slots: Vec<(usize, f32)> = (0..ctrls.min(QUICK.len())).map(|i| (i, x + ITEM_HEIGHT / 2.0 + step * i as f32)).collect();
        quick_actions(ui, state, bar, &slots, icons, skin.text);
        if ctrls > QUICK.len() {
            home_button(ui, state, bar, x + ITEM_HEIGHT / 2.0 + step * QUICK.len() as f32, &skin);
        }
        x += step * ctrls as f32;
    }
    if overflow {
        more_menu(ui, state, &skin, bar, x, &all[shown..], ctrls);
    } else if right - x >= TAB_MIN {
        let tab = Rect::from_min_max(pos2(x, bar.top()), pos2(right, bar.bottom()));
        doc_tab(&mut row(ui, tab), state, pal);
    }
}

/// The "More" button at `x` and its menu: the menus, quick actions and Home
/// that the row had no room for, with the commands they always run.
fn more_menu(ui: &mut Ui, state: &mut State, skin: &theme::AppBar, bar: Rect, x: f32, hidden: &[Menu], ctrls: usize) {
    let rect = Rect::from_min_size(pos2(x, bar.center().y - ITEM_HEIGHT / 2.0), egui::vec2(ITEM_HEIGHT, ITEM_HEIGHT));
    let resp = ui.interact(rect, ui.scope_id().with("camcraft-app-bar-more"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, MORE));
    if resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(ITEM_RADIUS), skin.hover);
    }
    let glyph = Rect::from_center_size(rect.center(), egui::Vec2::splat(solidcraft_ui_kit::app_bar::ITEM_ICON_SIZE));
    solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "chevron", skin.text);
    // The kit's menu popup (#5959): the hidden menus as submenus, then the
    // quick actions and Home. The rows are built only while it is open.
    if !resp.clicked() && !KitMenu::response_is_open(&resp) {
        return;
    }
    let machine = camcraft_app::part_in_spindle::work_kind(&state.world, None);
    let mut rows = Rows::default();
    let mut items = Vec::new();
    for &m in hidden {
        let children = menu_items(&mut rows, state, m, machine);
        items.push(rows.submenu(m.title(), children));
    }
    if !hidden.is_empty() {
        items.push(solidcraft_ui_kit::Item::sep());
    }
    for q in QUICK.iter().skip(ctrls) {
        items.push(rows.item(q.name, Act::Run(q.cmd)).on_if(enabled(q.cmd, state)));
    }
    if ctrls <= QUICK.len() {
        items.push(rows.item(home::HOME, Act::Home));
    }
    let out = KitMenu::button_items_output(&resp, &items);
    rows.run(ui, state, &out);
}
