//! The text menus of the application bar beside the kit's File button
//! (#9758, #9761): View and Library. Each is one entry of `MENUS` (its key, its text, its
//! AccessKit name and its rows), drawn with the kit's own control
//! (`Control::File`) and opening the kit's menu popup, as File does. A menu
//! is always there: with the ribbon open or folded, and with every card
//! closed. A further menu is one more entry. The rows are in `view_menus`; a
//! pick only files a layout request or opens a window.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no vendor material.

use egui::{Rect, Sense, Ui, pos2, vec2};
use solidcraft_ui_kit::Item;
use solidcraft_ui_kit::app_bar::{Control, control_size, item_opacity, paint_item};

use crate::state::State;

use super::menu_rows::{Rows, menu_items_of_view};

/// The View button's AccessKit name: the File button says "File menu".
pub(in crate::egui_app) const VIEW_MENU: &str = "View menu";
/// The space between two menu buttons, as the kit puts between two bar items.
const GAP: f32 = 4.0;

/// One text menu of the bar: its key (the popup id), its text, its
/// AccessKit name, and the function that builds its rows.
struct BarMenu {
    key: &'static str,
    label: &'static str,
    name: &'static str,
    rows: fn(&mut Rows, &State) -> Vec<Item>,
}

/// The menus right of File, in bar order.
const MENUS: [BarMenu; 2] = [
    BarMenu { key: "view", label: "View", name: VIEW_MENU, rows: menu_items_of_view },
    BarMenu { key: "library", label: "Library", name: super::library_menu::LIBRARY_MENU, rows: super::library_menu::items },
];

/// The keys of the menus in the bar (the guard of the visible places reads them).
#[cfg(test)]
pub(in crate::egui_app) fn menu_keys() -> Vec<&'static str> {
    MENUS.iter().map(|m| m.key).collect()
}

/// Draw the menus right of `file` (the kit's File button), each with its
/// popup. Gives the x where the app's part of the bar may go on.
pub(super) fn menu_buttons(ui: &mut Ui, state: &mut State, file: Rect) -> f32 {
    let ctx = ui.ctx().clone();
    let mut right = file.right();
    for menu in &MENUS {
        let control = Control::File { label: menu.label, enabled: true, open: false };
        let size = control_size(&ctx, control);
        let rect = Rect::from_min_size(pos2(right + GAP, file.center().y - size.y / 2.0), vec2(size.x, size.y));
        let id = super::app_bar::menu_popup_id(ui, menu.key);
        // A way in that is no click (the command search) asks the menu to open.
        let asked = state.bar_menu_ask == Some(menu.key);
        if asked {
            state.bar_menu_ask = None;
            ctx.data_mut(|d| d.insert_temp(id.with("open"), true));
        }
        let open = super::app_bar::bar_menu_open(&ctx, id);
        let resp = ui.interact(rect, ui.scope_id().with(("ab", menu.key)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, menu.name));
        paint_item(ui, rect, Control::File { label: menu.label, enabled: true, open }, &resp, item_opacity(&ctx, menu.key), menu.key);
        super::app_bar::bar_menu(ui, state, id, (rect, resp.clicked(), asked), |rows, state| (menu.rows)(rows, state));
        right = rect.right();
    }
    right
}
