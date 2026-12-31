//! An open tool or holder over the whole library window (the user, 24 Dec):
//! "‹ List" with the name at the top, the fields in one scrolling column at
//! the left, and the drawing to scale in the room that is left, where it stays
//! in view while the fields scroll. A narrow window puts the drawing under the
//! fields. The tool editor stands in it, and a shipped holder or a tool of
//! the Library page opens in it read-only; the list comes back with the row,
//! the search and the scroll place that it had.
//! Provenance: our own layout over the SolidCraft kit's cards and text; no
//! HSMWorks material involved.

use egui::{Rect, Ui, Vec2, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{CheckStatus, Text, check_status_line, scope, text};

use super::frame::BACK;
use super::{holder_shelf, holder_view, item_actions, list, model, preview, tool_card};
use crate::egui_app::layout::button;
use crate::egui_app::library_view;
use crate::state::{EditorFace, LibraryPage, State, ToolSource};

/// The least room with the drawing beside the fields.
pub(crate) const BESIDE: f32 = 640.0;
/// The fields' share of the room, and its bounds: the table of the cutting
/// data takes about 700 pt.
const SHARE: f32 = 0.42;
const FIELDS: std::ops::RangeInclusive<f32> = 300.0..=720.0;
const GAP: f32 = 14.0;
/// The least drawing beside the fields.
const DRAWING_MIN: f32 = 320.0;
/// The height of a drawing under the fields.
const UNDER_H: f32 = 330.0;
/// What Duplicate does with a shipped holder.
pub(crate) const COPY_HOLDER: &str = "Makes a holder of your own that you can edit.";

/// The fields' and the drawing's widths in a page `room` wide, or `None` when
/// the drawing stands under the fields. `table`: the fields hold a table that
/// needs their full width.
#[must_use]
pub(crate) fn columns(room: f32, table: bool) -> Option<(f32, f32)> {
    let most = (room - GAP - DRAWING_MIN).clamp(*FIELDS.start(), *FIELDS.end());
    let fields = if table { most } else { (room * SHARE).clamp(*FIELDS.start(), most) }.round();
    (room >= BESIDE).then_some((fields, room - fields - GAP))
}

/// The row at the top: the way back, the name, what it is, and `more` of the
/// page: it stays in view while the fields scroll. Gives whether the way back
/// was clicked.
pub(super) fn head(ui: &mut Ui, name: &str, about: &str, more: impl FnOnce(&mut Ui)) -> bool {
    let _s = crate::frame_cost::span(super::frame::HEADER_SPAN);
    let size = vec2(ui.available_width(), Tokens::get().control_height);
    let back = ui
        .allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let back = button(ui, BACK).on_hover_text("Back to the list").clicked();
            scope(ui, |ui| {
                ui.spacing_mut().item_spacing.x = Tokens::get().space_12;
                text(ui, name, Text::Heading("whole-name"));
                // The kit's note takes the whole row: nothing could follow it.
                ui.weak(about);
                more(ui);
            });
            back
        })
        .inner;
    ui.add_space(Tokens::get().space_4);
    back
}

/// The scroll of the fields: one for the window (`card::page_of`).
const SCROLL: &str = "whole-page";

/// The fields and the drawing in the room that `ui` has left, for the item
/// `of`. `drawing` gets the size that it fills. `table`: see [`columns`].
pub(super) fn sides<S>(ui: &mut Ui, (of, table): (&str, bool), s: &mut S, fields: impl FnOnce(&mut Ui, &mut S), drawing: impl FnOnce(&mut Ui, &mut S, Vec2)) {
    let room = ui.available_rect_before_wrap();
    if let Some((left, right)) = columns(room.width(), table) {
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, room.top()), vec2(w, room.height()));
        library_view::place(ui, "whole-fields", at(room.left(), left), |ui| {
            library_view::card::page_of(ui, SCROLL, of, |ui| fields(ui, s));
        });
        library_view::place(ui, "whole-drawing", at(room.right() - right, right), |ui| drawing(ui, s, vec2(right, room.height())));
    } else {
        library_view::card::page_of(ui, SCROLL, of, |ui| {
            fields(ui, s);
            ui.add_space(Tokens::get().space_12);
            let width = ui.available_width();
            drawing(ui, s, vec2(width, UNDER_H));
        });
    }
}

/// The shipped item of `page`, read-only. Gives whether to go back.
pub(super) fn draw(ui: &mut Ui, state: &mut State, page: LibraryPage) -> bool {
    match page {
        LibraryPage::Holders => holder(ui, state),
        LibraryPage::Tools => tool(ui, state),
    }
}

fn holder(ui: &mut Ui, state: &mut State) -> bool {
    let Some(holder_shelf::Picked::Shipped(name)) = holder_shelf::picked(state) else { return true };
    let Some(e) = holder_view::entry(&name) else { return true };
    let back = head(ui, &name, &holder_view::about(&e, state.units()), |_| {});
    let mut open = None;
    scope(ui, |ui| {
        sides(
            ui,
            (&format!("holder {name}"), false),
            state,
            |ui, state| {
                check_status_line(ui, "holder-verdict", holder_view::SHIPPED, CheckStatus::Ok);
                open = holder_view::sizes(ui, state, &name, &e);
            },
            |ui, state, size| holder_view::drawing(ui, state, &e, size),
        );
    });
    if let Some(name) = open {
        super::leave::open_tool(state, &name);
    }
    back
}

fn tool(ui: &mut Ui, state: &mut State) -> bool {
    let Some(r) = list::selected(state) else { return true };
    let back = head(ui, &r.name, &tool_card::about(ToolSource::Catalog, &r, state.units()), |_| {});
    let mut face: EditorFace = state.tool_library.as_ref().and_then(|v| v.shelf.whole).unwrap_or_default();
    scope(ui, |ui| {
        sides(
            ui,
            (&format!("shipped {}", r.name), false),
            state,
            |ui, state| tool_card::facts(ui, state, ToolSource::Catalog, &r),
            |ui, state, size| match model::stored(state, &r, ToolSource::Catalog) {
                Some(m) => {
                    super::window::host_style(ui);
                    preview::draw_model(ui, &m, state.units(), &mut face, size);
                }
                None => {
                    text(ui, tool_card::NO_DRAWING, Text::Note("tool-drawing-missing"));
                }
            },
        );
    });
    if let Some(v) = state.tool_library.as_mut().filter(|v| v.shelf.whole.is_some()) {
        v.shelf.whole = Some(face);
    }
    back
}

/// The footer's left slot of an open shipped item: a copy that can be edited.
pub(super) fn actions(ui: &mut Ui, state: &mut State, page: LibraryPage) {
    match page {
        LibraryPage::Holders => holder_shelf::duplicate(ui, state, true),
        LibraryPage::Tools => item_actions::duplicate(ui, state, ToolSource::Catalog, false),
    }
}
