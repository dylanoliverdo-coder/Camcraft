//! The right end of the ribbon's tab row (#5499, UI revD slice 7a): the
//! "Search commands" field with its result list, and the Fold / Open
//! button. The field and the rows are the SolidCraft kit's
//! `CommandSearch` and `MenuItem::search_row`; the command list is
//! `ribbon_search`'s. Provenance: our own design notes and the revD
//! mockups of 2026-11-29; no HSMWorks material involved.

use egui::{Event, Key, Pos2, Rect, Sense, Ui, UiBuilder, Vec2};
use solidcraft_theme::Tokens as KitTokens;
use solidcraft_ui_kit::ribbon as kit;
use solidcraft_ui_kit::{CommandSearch, Icon, Menu, MenuItem, SearchFieldGeometry};

use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::Tokens;

use super::gates::icon_of;
use super::ribbon_search::{self, Hit};

/// The AccessKit name of the Fold button while the ribbon is open.
pub(in crate::egui_app) const FOLD_NAME: &str = "Fold";
/// The AccessKit name of the same button while the ribbon is folded.
pub(in crate::egui_app) const OPEN_NAME: &str = "Open";
/// The AccessKit name of the search field.
pub(in crate::egui_app) const SEARCH_NAME: &str = "Search commands";
/// The key that puts the focus in the search field.
pub(in crate::egui_app) const SEARCH_KEY: &str = "S";

/// The key `S` with no text field focused opens the search: the focus
/// goes into the field. The key's text event is dropped, so that the
/// letter does not land in the field. A key with the command or alt
/// modifier is a shortcut of the table and stays.
pub(in crate::egui_app) fn take_key(ui: &mut Ui, state: &mut State) {
    if state.ribbon_view.search_open {
        return;
    }
    // A focused tab (a click leaves the focus there) is not a text field.
    let typing = ui.memory(|m| m.focused().is_some()) && !super::mode_tabs::tab_has_focus(ui, state);
    if typing {
        return;
    }
    let pressed = ui.input(|i| i.key_pressed(Key::S) && !i.modifiers.command && !i.modifiers.alt);
    if !pressed {
        return;
    }
    ui.input_mut(|i| {
        i.events.retain(|e| !matches!(e, Event::Key { key: Key::S, .. }));
        i.events.retain(|e| !matches!(e, Event::Text(t) if t.eq_ignore_ascii_case("s")));
    });
    state.ribbon_view.open_search();
}

/// The room that the tab row leaves free at the band's right end: the
/// Fold / Open button (the wider of its two words, so that the tabs do
/// not jump when it toggles) and the narrowest search field. The tab
/// row fits its tabs, and its "»" door, left of this room.
pub(super) fn reserved_width(ui: &Ui, pal: &Tokens, band: Rect) -> f32 {
    let kt = KitTokens::get();
    let h = kt.control_height.min((band.height() - 2.0 * kit::CARD_INSET).max(0.0));
    let gap = pal.item_spacing_x;
    let font = egui::FontId::proportional(pal.font_label);
    let word_w = [FOLD_NAME, OPEN_NAME]
        .into_iter()
        .map(|w| ui.painter().layout_no_wrap(w.to_owned(), font.clone(), pal.text).size().x)
        .fold(0.0_f32, f32::max);
    let fold_w = word_w + pal.font_label * 0.6 + 3.0 * pal.ribbon_tab_pad_x * 0.5;
    2.0 * gap + fold_w + CommandSearch::compact_width(h)
}

/// The room that the right end takes: the search field and the Fold
/// button, from the band's right edge. Returns the left edge of the
/// cluster.
pub(super) fn right_end(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    icons: Option<&IconSet>,
    band: Rect,
    min_left: f32,
) -> f32 {
    let kt = KitTokens::get();
    let inset = kit::CARD_INSET;
    let h = kt.control_height.min((band.height() - 2.0 * inset).max(0.0));
    let top = band.center().y - h * 0.5;
    let gap = pal.item_spacing_x;
    // The Fold / Open button at the right end.
    let word = if state.ribbon_view.folded { OPEN_NAME } else { FOLD_NAME };
    let galley = ui
        .painter()
        .layout_no_wrap(word.to_owned(), egui::FontId::proportional(pal.font_label), pal.text);
    let mark = pal.font_label * 0.6;
    let pad = pal.ribbon_tab_pad_x * 0.5;
    let fold_w = galley.size().x + mark + 3.0 * pad;
    let fold = Rect::from_min_size(Pos2::new(band.right() - gap - fold_w, top), Vec2::new(fold_w, h));
    fold_button(ui, state, pal, fold, word, galley);
    // The search field left of it: its closed width, or less on a narrow bar.
    let want = CommandSearch::closed_width(ui.ctx(), Some(SEARCH_KEY));
    let room = (fold.left() - gap - min_left).max(0.0);
    let w = want.min(room).max(CommandSearch::compact_width(h).min(room));
    let field = Rect::from_min_size(Pos2::new(fold.left() - gap - w, top), Vec2::new(w, h));
    search_field(ui, state, pal, icons, field);
    field.left()
}

fn fold_button(ui: &mut Ui, state: &mut State, pal: &Tokens, r: Rect, word: &str, galley: std::sync::Arc<egui::Galley>) {
    let resp = ui.interact(r, ui.scope_id().with("ribbon-fold"), Sense::click());
    let p = ui.painter();
    if resp.is_pointer_button_down_on() {
        p.rect_filled(r, pal.radius_widget, pal.selection_bg);
    } else if resp.hovered() {
        p.rect_filled(r, pal.radius_widget, pal.field_hover);
    }
    let pad = pal.ribbon_tab_pad_x * 0.5;
    let mark = pal.font_label * 0.6;
    // The chevron points up while the ribbon can fold, down while it can open.
    let (mx, my) = (r.left() + pad + mark * 0.5, r.center().y);
    let s = if state.ribbon_view.folded { 1.0 } else { -1.0 };
    p.add(egui::Shape::line(
        vec![
            Pos2::new(mx - mark * 0.5, my - s * mark * 0.2),
            Pos2::new(mx, my + s * mark * 0.2),
            Pos2::new(mx + mark * 0.5, my - s * mark * 0.2),
        ],
        egui::Stroke::new(1.5, pal.text_dim),
    ));
    let text_h = galley.size().y;
    p.galley(Pos2::new(mx + mark * 0.5 + pad, r.center().y - text_h * 0.5), galley, pal.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, word));
    let clicked = resp.clicked();
    let tip = if state.ribbon_view.folded {
        "Open the ribbon: show its command row again"
    } else {
        "Fold the ribbon to its tab row: the view takes the room"
    };
    resp.on_hover_text(tip);
    if clicked {
        super::mode_tabs::close_doors(state);
        state.ribbon_view.mode_open = false;
        state.set_ribbon_folded(!state.ribbon_view.folded);
    }
}

/// The search field in `field` and, while it holds text, its result list.
fn search_field(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>, field: Rect) {
    let view = &mut state.ribbon_view;
    // Esc clears the field and closes it.
    if view.search_open && ui.input(|i| i.key_pressed(Key::Escape)) {
        view.close_search();
    }
    let open = view.search_open;
    let focus = std::mem::take(&mut view.search_focus);
    let h = field.height();
    let mut query = std::mem::take(&mut view.search);
    let before = query.clone();
    let geometry = SearchFieldGeometry {
        height: h,
        radius: CommandSearch::field_radius(if open { 1.0 } else { 0.0 }, true),
        progress: if open { 1.0 } else { 0.0 },
    };
    let resp = ui
        .scope_builder(UiBuilder::new().max_rect(field), |ui| {
            CommandSearch::field(ui, &mut query, false, focus, open, geometry, Some(SEARCH_KEY), 80)
        })
        .inner;
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_label(SEARCH_NAME));
    // A closed field is not editable: a click on it opens it.
    if !open {
        let click = ui.interact(field, ui.scope_id().with("ribbon-search-open"), Sense::click());
        if click.clicked() {
            state.ribbon_view.open_search();
        }
        state.ribbon_view.search = query;
        return;
    }
    if query != before {
        state.ribbon_view.search_sel = 0;
    }
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    let (down, up) = ui.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp)));
    let found = ribbon_search::hits(state, &query);
    let last = found.len().saturating_sub(1);
    let sel = &mut state.ribbon_view.search_sel;
    *sel = (*sel).min(last);
    if down {
        *sel = (*sel + 1).min(last);
    }
    if up {
        *sel = sel.saturating_sub(1);
    }
    let sel = *sel;
    let mut picked: Option<Hit> = None;
    if enter && (resp.has_focus() || resp.lost_focus()) {
        picked = found.get(sel).cloned();
    }
    let mut over_list = false;
    if !query.trim().is_empty() {
        let (clicked, rect) = results(ui, pal, icons, field, &query, &found, sel);
        over_list = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p));
        if let Some(hit) = clicked {
            picked = Some(hit);
        }
    }
    state.ribbon_view.search = query;
    if let Some(hit) = picked {
        ribbon_search::run(state, &hit);
        if let Some(f) = hit.field {
            super::op_field_search::request(ui.ctx(), f);
        }
        state.ribbon_view.close_search();
        return;
    }
    // Focus that leaves the field closes it, unless it went to the list.
    if !focus && !resp.has_focus() && !over_list {
        state.ribbon_view.close_search();
    }
}

/// The result list under the field: the kit's menu card with the kit's
/// search rows (each wears its button's glyph) and a line of keys. Returns
/// the row that was clicked and the list's rect.
fn results(
    ui: &mut Ui,
    pal: &Tokens,
    icons: Option<&IconSet>,
    field: Rect,
    query: &str,
    found: &[Hit],
    sel: usize,
) -> (Option<Hit>, Rect) {
    let kt = KitTokens::get();
    let width = CommandSearch::width().max(field.width());
    let pos = Pos2::new((field.right() - width).max(ui.max_rect().left()), field.bottom() + 4.0);
    let mut clicked = None;
    let base = ui.scope_id().with("ribbon-search-results");
    let area = egui::Area::new(base)
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .movable(false)
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            Menu::frame().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if found.is_empty() {
                    ui.label(egui::RichText::new("No command found").color(kt.form_dim));
                }
                for (k, hit) in found.iter().enumerate() {
                    let id = format!("ribbon-search-{k}");
                    let glyph = icon_of(hit.cmd);
                    let ink = pal.text;
                    let paint = move |p: &egui::Painter, r: Rect, opacity: f32| {
                        let tint = ink.gamma_multiply(opacity);
                        if let Some(tex) = icons.and_then(|s| glyph.and_then(|g| s.texture(g))) {
                            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                            p.image(tex.id(), Rect::from_center_size(r.center(), Vec2::splat(r.width())), uv, tint);
                        }
                    };
                    let mut item = MenuItem::new(&id, &hit.name, Icon::Paint(&paint));
                    item.shortcut = &hit.key;
                    item.enabled = hit.live;
                    item.highlighted = k == sel;
                    // A disabled row says why where a live one names its place.
                    let path = hit.why.as_deref().unwrap_or(&hit.path);
                    let resp = item.search_row(ui, query, path, None);
                    let tip = hit.why.clone().unwrap_or_else(|| hit.path.clone());
                    ui.ctx().accesskit_node_builder(resp.id, |b| {
                        b.set_description(tip.as_str());
                        if !hit.live {
                            b.set_disabled();
                        }
                    });
                    if resp.clicked() {
                        clicked = Some(hit.clone());
                    }
                }
                ui.add_space(kt.space_4);
                ui.label(egui::RichText::new("Up and Down select, Enter runs, Esc closes").color(kt.form_dim).size(kt.font_small));
            });
        });
    (clicked, area.response.rect)
}
