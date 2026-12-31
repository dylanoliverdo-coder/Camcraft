//! Esc and the text focus of the operation page (flow slice 19, D34). What Esc
//! does is decided before the frame draws, as the footer of the last frame
//! said it: a field that gives its focus back on Esc must not make the same
//! key drop the edits too.
//! Provenance: our own page law; no vendor material.

use egui::{Context, Key, Ui};

use crate::op_draft::NextEsc;
use crate::state::State;

use super::super::fields::{numeric, refused, typed_first};
use super::super::kit_window;

/// Before the panes draw: end a field that a command waits for, and read what
/// Esc is for in this frame.
pub(in crate::egui_app) fn before(ctx: &Context, state: &mut State) -> Option<NextEsc> {
    state.op_page.drawn = false;
    let page = super::super::pages::page_id::of(state);
    if std::mem::take(&mut state.op_page.refusals_dropped) {
        refused::discard(ctx, &page);
    }
    state.op_page.refused_text = refused::label(ctx, &page);
    let ending = std::mem::take(&mut state.op_page.end_typing);
    // A press that waited for the field runs in this frame; the next one says
    // what could not land.
    let given = typed_first::take_given(ctx);
    let mut ran = std::mem::replace(&mut state.op_page.given, given);
    if given {
        ctx.request_repaint();
    }
    if !ending && !state.op_page.held.is_empty() {
        // The field gave its number to the draft in the last frame: the doors
        // that waited for it run now.
        for door in std::mem::take(&mut state.op_page.held) {
            door(state);
        }
        ran = true;
    }
    // Text that is no number cannot land: the user leaves, and is told.
    let left = std::mem::replace(&mut state.op_page.page, page);
    if (ran || left != state.op_page.page)
        && let Some(field) = refused::say_once(ctx, &left)
    {
        *state.status = format!("{} - {field}: not applied, the text is no number", state.status.as_str());
    }
    if ending {
        // The field commits its number in this frame; the command that waits
        // runs in the next one.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        state.op_page.typing = false;
        ctx.request_repaint();
    }
    if !ctx.input(|i| i.key_pressed(Key::Escape)) {
        return None;
    }
    let taken = state.display_menu_open
        || state.tree_menu.is_some()
        || state.ribbon_more.is_some()
        || state.ribbon_view.search_open
        || state.ribbon_view.mode_open
        || super::super::panes::ribbon_row::any_fixed_open(ctx)
        || egui::Popup::is_any_open(ctx)
        || solidcraft_ui_kit::Menu::any_open(ctx)
        || ctx.memory(|m| m.top_modal_layer().is_some());
    (!taken).then(|| state.next_esc())
}

/// After everything drew: Esc is the page's, when nothing took the key.
pub(in crate::egui_app) fn after(ctx: &Context, state: &mut State, esc: Option<NextEsc>) {
    if let Some(next) = esc
        && state.op_page.drawn
        && ctx.input(|i| i.key_pressed(Key::Escape))
    {
        state.page_esc(next);
        ctx.request_repaint();
    }
    // A command waits for the field that is typed in.
    if state.op_page.end_typing || !state.op_page.held.is_empty() {
        ctx.request_repaint();
    }
}

/// Does a text field in `pane`, or a number field, have the keys? The setup page asks
/// too: a save or a post takes the number that is typed there first.
pub(in crate::egui_app) fn typing(ui: &Ui, pane: egui::Rect) -> bool {
    let ctx = ui.ctx();
    let text = ui.memory(egui::Memory::focused).is_some_and(|id| {
        egui::TextEdit::load_state(ctx, id).is_some() && ctx.read_response(id).is_some_and(|r| pane.intersects(r.rect))
    });
    text || numeric::editing(ui)
}

/// The one registration of a page with the typed-first rule: the field of
/// `pane` that has the caret, when `typing` says that a number or text is typed
/// in `pane`. Each page that has fields calls it once at the end of its frame
/// (the operation page and the setup page). Gives back whether the field is of
/// the page, and not of a window over it.
pub(in crate::egui_app) fn register(ui: &Ui, state: &mut State, pane: egui::Rect, typing: bool) -> bool {
    let focused = ui.memory(egui::Memory::focused);
    let own = focused.filter(|id| typing && typed_first::on_page(ui, pane, *id));
    state.op_page.typing_here = own.is_some();
    typed_first::note(ui.ctx(), own);
    own.is_some()
}

/// The end of the page's own frame: whether one of its text fields has the
/// keys, and what stands over the page.
pub(super) fn note(ui: &Ui, state: &mut State, pane: egui::Rect) {
    let ctx = ui.ctx();
    state.op_page.typing = typing(ui, pane);
    // A number in a window over the page is the window's.
    register(ui, state, pane, state.op_page.typing);
    state.op_page.drawn = true;
    // A window of the key-owner list (#8476) owns Esc as it owns the scene keys.
    state.op_page.esc_above = if kit_window::any_open(ctx) || super::super::panes::window_on_top(state).is_some() {
        Some("closes the open window first")
    } else if crate::measure_pick::collecting(state) {
        Some("stops measuring")
    } else {
        None
    };
}

/// The field that the document refused: open its group, go to its row and
/// mark it.
pub(super) fn mark(ctx: &Context, state: &mut State, page: &str) {
    if state.op_page.mark.as_ref().is_none_or(|(name, _)| name != page) {
        return;
    }
    let Some((_, mark)) = state.op_page.mark.take() else { return };
    let (Some(label), Some(section)) = (mark.label, mark.section) else { return };
    state.show_refused(section);
    super::super::layout::field_find::request_row(ctx, label, page);
    super::super::layout::field_mark::set(ctx, page, label, section, state.doc_version);
}
