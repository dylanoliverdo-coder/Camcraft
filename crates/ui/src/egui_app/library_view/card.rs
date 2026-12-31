//! Flow v2 slice 31: the detail card of a library page, shared by each
//! library window: a kit card that fills the room the list leaves, the star
//! button of the selected entry at its top, and the entry's sections in a
//! scroll under it. The caller draws the content and applies the star.
//! Provenance: our own glue over the SolidCraft kit's `CardSurface` and
//! button (flow v2 design 2.1); no HSMWorks material involved.

use egui::{Id, ScrollArea, Ui, Vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::CardSurface;

use super::list::{ADD, REMOVE};
use crate::egui_app::layout::button;

/// [`detail`] of the page of one item, `of`: another item starts at the top.
/// The scroll has one place in egui's memory, not one for each name.
pub(crate) fn page_of(ui: &mut Ui, salt: &str, of: &str, content: impl FnOnce(&mut Ui)) {
    let last = Id::unique("library-page-of").with(salt);
    let same = ui.data_mut(|d| {
        let was = d.get_temp_mut_or_default::<String>(last);
        let same = was == of;
        if !same {
            of.clone_into(was);
        }
        same
    });
    card(ui, salt, None, !same, content);
}

/// The detail card in the room `ui` has. `star`: the selected entry's mark
/// (`None` with nothing selected: no button). `salt` names the scroll.
/// Returns whether the star button was clicked.
pub(crate) fn detail(ui: &mut Ui, salt: &str, star: Option<bool>, content: impl FnOnce(&mut Ui)) -> bool {
    card(ui, salt, star, false, content)
}

fn card(ui: &mut Ui, salt: &str, star: Option<bool>, top: bool, content: impl FnOnce(&mut Ui)) -> bool {
    let t = Tokens::get();
    let room = ui.available_size();
    let pad = t.space_16;
    let mut clicked = false;
    CardSurface(t).frame().inner_margin(pad).show(ui, |ui| {
        let inner = (room - Vec2::splat(2.0 * pad + 2.0)).max(Vec2::ZERO);
        ui.set_min_size(inner);
        ui.set_max_size(inner);
        let spare = if star.is_some() { t.control_height + t.space_8 } else { 0.0 };
        if let Some(on) = star {
            clicked = button(ui, if on { REMOVE } else { ADD }).clicked();
        }
        let area = ScrollArea::vertical().id_salt(salt).max_height((inner.y - spare).max(0.0)).auto_shrink([false, false]);
        let area = if top { area.vertical_scroll_offset(0.0) } else { area };
        area.show(ui, content);
    });
    clicked
}
