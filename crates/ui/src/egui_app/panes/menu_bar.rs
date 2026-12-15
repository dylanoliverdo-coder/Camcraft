//! The in-app menus (#4484): File, Edit, View, Operations, Window and Help
//! (the revD set, #4498), read from the same command table as the ribbon. Since #5232 they
//! sit in the kit's application bar (`app_bar.rs`); since #5959 their rows
//! are SolidCraft kit menu items (`menu_rows.rs`). Our own design notes
//! (desktop menu-bar convention), no third-party text.

use egui::{Color32, Ui};

use solidcraft_ui_kit::Menu as KitMenu;

use crate::state::State;

use crate::egui_app::theme::{self, Tokens};

#[cfg(test)]
use camcraft_app::machine::Kind;

#[cfg(test)]
use super::cmd::Cmd;
use super::menu_rows::{Rows, menu_items};
#[cfg(test)]
use super::table;
use super::table::Menu;

/// The revD mockup's application bar height, in points.
const BAR_H: f32 = 36.0;
/// The space between two menu titles, text to text (revD: about 28 points).
pub(in crate::egui_app) const MENU_GAP: f32 = 28.0;
/// The padding at each side of a menu title's text, in points.
pub(in crate::egui_app) const MENU_PAD: f32 = 6.0;
/// The type size of the menu titles (revD: 13 points).
pub(in crate::egui_app) const MENU_TYPE: f32 = 13.0;

/// The height of the application bar that holds the menus (#5232): the
/// revD mockup's 36 points, or one control row and its margin when the
/// theme is taller. The kit's items (26 points) centre on the bar. Whole
/// points, so the ribbon keeps its pixel grid.
#[must_use]
pub fn menu_bar_h(t: &Tokens) -> f32 {
    (t.control_height + 4.0).max(t.font_row * 1.3 + 6.0).max(BAR_H).round()
}

/// The height of an item that the app draws in the bar (a quick action,
/// the document tab): the kit's item height, cut to the bar.
#[must_use]
pub(super) fn bar_item_h(bar: f32) -> f32 {
    solidcraft_ui_kit::app_bar::ITEM_HEIGHT.min(bar)
}

/// The style of the bar's menu titles: SolidCraft's application bar ink
/// (#655), with a quiet hover and open fill. The menus that open from it
/// keep the window's theme.
pub(super) fn bar_style(pal: &Tokens) -> impl Fn(&mut egui::Style) + Send + Sync + 'static {
    let bar = theme::app_bar(pal);
    move |s: &mut egui::Style| {
        egui::containers::menu::menu_style(s);
        // revD: 13 pt type in the bar.
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(MENU_TYPE));
        s.override_font_id = Some(egui::FontId::proportional(MENU_TYPE));
        s.spacing.button_padding.x = MENU_PAD;
        s.spacing.item_spacing.x = MENU_GAP - 2.0 * MENU_PAD;
        let w = &mut s.visuals.widgets;
        s.visuals.override_text_color = Some(bar.text);
        for (state, fill) in [(&mut w.inactive, Color32::TRANSPARENT), (&mut w.hovered, bar.hover), (&mut w.active, bar.open), (&mut w.open, bar.open)] {
            state.weak_bg_fill = fill;
            state.fg_stroke.color = bar.text;
            state.bg_stroke = egui::Stroke::NONE;
        }
    }
}

/// The menu titles in `list`, in one row of the application bar; each
/// opens its rows on the kit's menu popup (#5959). Each row runs what the
/// old row ran (`menu_rows::Rows::run`), so the menu adds no state change of
/// its own (AGENTS.md "Everything Is a Command"). While a menu is open, the
/// pointer on another title opens that one (the desktop menu-bar rule).
/// Returns the right edge of the last title: egui's menu bar takes the
/// whole row, so a piece after it is placed from this edge.
pub(super) fn menus(ui: &mut Ui, state: &mut State, pal: &Tokens, list: &[Menu]) -> f32 {
    let machine = camcraft_app::part_in_spindle::work_kind(&state.world, None);
    let mut right = ui.cursor().left();
    let open_key = ui.scope_id().with("camcraft-open-menu");
    let was_open = ui.ctx().data(|d| d.get_temp::<Option<Menu>>(open_key)).flatten();
    egui::MenuBar::new().style(bar_style(pal)).ui(ui, |ui| {
        let mut titles = Vec::with_capacity(list.len());
        for &m in list {
            let resp = ui.add(egui::Button::new(m.title()).selected(was_open == Some(m)));
            right = right.max(resp.rect.right());
            // The bar's titles share words with other buttons (the browser's
            // View door, the Setup page): the AccessKit name says "menu".
            let name = format!("{} menu", m.title());
            ui.ctx().accesskit_node_builder(resp.id, |b| b.set_label(name));
            titles.push((m, resp));
        }
        let open = titles.iter().position(|(_, r)| KitMenu::response_is_open(r));
        let hovered = titles.iter().position(|(_, r)| r.hovered());
        if let (Some(k), Some(h)) = (open, hovered)
            && k != h
            && let (Some((_, from)), Some((_, to))) = (titles.get(k), titles.get(h))
        {
            KitMenu::dismiss(ui.ctx(), from.id.with("shared_menu"));
            KitMenu::open_button(to);
        }
        let mut now_open = None;
        for (m, resp) in &titles {
            // The rows are built only while the menu is open.
            if !resp.clicked() && !KitMenu::response_is_open(resp) {
                continue;
            }
            let mut rows = Rows::default();
            let items = menu_items(&mut rows, state, *m, machine);
            let out = KitMenu::button_items_output(resp, &items);
            rows.run(ui, state, &out);
            if out.open {
                now_open = Some(*m);
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(open_key, now_open));
    });
    right
}

/// Every command the menu bar lists for a machine: the section doors and
/// their kinds, then the table's menu rows. Pure, for the table tests.
#[cfg(test)]
pub(in crate::egui_app) fn menu_cmds(machine: Kind) -> Vec<Cmd> {
    let mut out = Vec::new();
    for (s, kinds) in super::menu_rows::sections(machine) {
        out.push(Cmd::More(s));
        out.extend(kinds.into_iter().map(Cmd::Create));
    }
    out.extend(table::TABLE.iter().filter(|r| r.menu.is_some()).map(|r| r.cmd));
    out
}

/// Every command the ribbon shows for a machine and its pins: the cells,
/// the section doors and the kinds behind them.
#[cfg(test)]
pub(in crate::egui_app) fn ribbon_cmds(machine: Kind, pinned: &[usize]) -> Vec<Cmd> {
    let mut out = Vec::new();
    for g in super::cmd::ribbon_plan(machine, pinned) {
        if let Some(s) = g.section {
            out.push(Cmd::More(s));
        }
        out.extend(g.cells);
    }
    out
}
