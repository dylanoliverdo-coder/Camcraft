//! Flow v2 slice 31: the frame of a library window, shared by each library
//! (machines first, workholding next): the kit `Window` at the accepted
//! library size, its pages under one kit `PageSwitch`, the body in the room
//! between the title row and the footer, and the footer with the item
//! actions at the left and Close and the one primary at the right. The
//! window is view state: it queues nothing itself.
//! Provenance: our own glue over the SolidCraft kit's `Window` and
//! `PageSwitch` (flow v2 design 2.1); no HSMWorks material involved.

use std::cell::RefCell;

use egui::{Id, Rect, Ui, Vec2, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Action, Menu, PageSwitch};

use super::place;
use crate::egui_app::kit_window;

/// The window's size at most, and the room it leaves around it.
const MAX_SIZE: Vec2 = vec2(1254.0, 900.0);
/// The size at most of a library whose items open over the whole window: the
/// drawing takes the room of a large screen. One size for the list and the
/// open item, so the window does not jump between them.
const MAX_LARGE: Vec2 = vec2(1680.0, 960.0);
const AROUND: Vec2 = vec2(48.0, 84.0);

/// What the window shows in its title row and its footer.
pub(crate) struct Frame<'a> {
    pub id: Id,
    /// The title row's icon and words.
    pub icon: &'a str,
    pub title: &'a str,
    /// The primary action's words (empty leaves it out), and whether it can run.
    pub primary: &'a str,
    pub ready: bool,
    /// The words of the button beside it; empty leaves it out (an editor
    /// that draws its own footer).
    pub close: &'a str,
    /// The larger window ([`MAX_LARGE`]).
    pub large: bool,
}

/// The window's card on a screen `screen`: its outer rect.
#[must_use]
pub(crate) fn card(screen: Rect) -> Rect {
    card_of(screen, false)
}

/// The card, or the `large` one.
#[must_use]
pub(crate) fn card_of(screen: Rect, large: bool) -> Rect {
    let size = (screen.size() - AROUND).min(if large { MAX_LARGE } else { MAX_SIZE }).max(Vec2::splat(320.0));
    Rect::from_center_size(screen.center(), size)
}

/// Draw the window. `body` gets the state and the height of the body block;
/// `left` draws the footer's left slot (the item actions). The state goes to
/// one closure at a time. Returns whether the title row's close was pressed,
/// and the footer's answer (Escape while the window is on top is Cancel).
pub(crate) fn window<S>(
    ctx: &egui::Context,
    frame: &Frame<'_>,
    state: &mut S,
    body: impl FnOnce(&mut Ui, &mut S, f32),
    left: impl FnOnce(&mut Ui, &mut S),
) -> (bool, Action) {
    let card = card_of(ctx.content_rect(), frame.large);
    let t = Tokens::get();
    // The card less the kit's title row, footer band, body margins and edge.
    let body_h = (card.height() - t.form_header_height - t.form_footer_height - 2.0 * t.space_12 - 2.0).max(0.0);
    let cell = RefCell::new(state);
    // Escape ends an open menu of the window first; the next one closes it.
    let menu = (egui::Popup::is_any_open(ctx) || Menu::any_open(ctx)) && ctx.input(|i| i.key_pressed(egui::Key::Escape));
    // The kit takes Enter after the body, so that it never picks the primary.
    // The footer's own menus and buttons still need it, and so does a window
    // that stands over this one.
    let enter: Vec<egui::Event> = ctx.input(|i| i.events.iter().filter(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, .. })).cloned().collect());
    let top = kit_window::is_top(ctx, frame.id);
    let (closed, action) = kit_window::library(
        ctx,
        frame.id,
        (frame.icon, frame.title),
        card,
        (frame.primary, frame.close),
        frame.ready,
        |ui| {
            if let Ok(mut s) = cell.try_borrow_mut() {
                body(ui, &mut s, body_h);
            }
        },
        |ui| {
            if let Ok(mut s) = cell.try_borrow_mut() {
                restore(ctx, &enter);
                left(ui, &mut s);
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            }
        },
    );
    if !top {
        restore(ctx, &enter);
    }
    (closed, if menu && action == Action::Cancel { Action::None } else { action })
}

/// Put the key events `held` back into this frame's input, once.
fn restore(ctx: &egui::Context, held: &[egui::Event]) {
    ctx.input_mut(|i| {
        for e in held {
            if !i.events.contains(e) {
                i.events.push(e.clone());
            }
        }
    });
}

/// The page switch at the top of a body block `height` tall. Returns whether
/// the page changed, and the rect under the switch.
pub(crate) fn pages(ui: &mut Ui, (salt, id): (&str, &str), names: &[&str], page: &mut usize, height: f32) -> (bool, Rect) {
    let t = Tokens::get();
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    let changed = place(ui, salt, room, |ui| PageSwitch::new(id, names).show(ui, page));
    let below = Rect::from_min_max(pos2(room.left(), room.top() + t.control_height + t.space_2), room.max);
    (changed, below)
}
