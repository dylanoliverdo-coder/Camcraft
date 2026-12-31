//! What is typed on the operation page goes in first: the one place at the
//! entry of a frame that no control of the window can go round. A press of the
//! mouse beside a field ends the field, and the button or the row runs at the
//! release, when the number is in its draft. A screen reader does not press: its
//! click ran in the frame that still had the number in the field, and the button
//! read the draft without it. So while a field of the page has the caret, a
//! request of a screen reader for another control, and a mouse press with its
//! release in one frame, wait here: the field ends in this frame, and the event
//! is given to the window in the next. No button, row or menu has to know of
//! it, and there is no list of them. The other pages and the windows keep their
//! own rule (`fields::owner`): a number that is left there is named, and not
//! applied.
//!
//! Keys that run a command go through `run_cmd`, a command from outside through
//! `State::run_queue`, and a call of an agent through `mcp_host`; each of them
//! waits there.
//! Provenance: our own rule over egui's documented plugin hooks; no vendor
//! material.

use egui::accesskit::Action;
use egui::{Context, Event, Id, Pos2, RawInput, Ui};

/// The events that wait for a field to end.
#[derive(Default)]
struct TypedFirst {
    held: Vec<Event>,
    /// The field to end in the pass that starts now.
    end: Option<Id>,
    /// The field was ended for the held events: they go in at the next pass,
    /// whatever has the caret then. An event never waits two times.
    ended: bool,
    /// The held events went in, since [`take_given`] asked last.
    given: bool,
}

fn key() -> Id {
    Id::unique("typed-first-field")
}

/// The page says at the end of its drawing which of its fields has the caret.
pub(in crate::egui_app) fn note(ctx: &Context, field: Option<Id>) {
    ctx.data_mut(|d| match field {
        Some(field) => {
            d.insert_temp(key(), field);
        }
        None => d.remove::<Id>(key()),
    });
}

/// Whether `field` is one of the page that draws in `ui` on `pane`, and not of a
/// window that is over it.
pub(in crate::egui_app) fn on_page(ui: &Ui, pane: egui::Rect, field: Id) -> bool {
    ui.ctx().read_response(field).is_some_and(|r| r.layer_id == ui.layer_id() && pane.intersects(r.rect))
}

/// Put the rule in this window. Each frame may call it; it is there once.
pub(in crate::egui_app) fn install(ctx: &Context) {
    if ctx.plugin_opt::<TypedFirst>().is_none() {
        ctx.add_plugin(TypedFirst::default());
    }
}

/// Forget the events that wait, for a test that looks at the press only.
#[cfg(test)]
pub(in crate::egui_app) fn forget_held(ctx: &Context) -> usize {
    ctx.with_plugin(|p: &mut TypedFirst| std::mem::take(&mut p.held).len()).unwrap_or(0)
}

/// Whether events that waited for a field went in since the last call: what they
/// pressed ran after the field had ended.
pub(in crate::egui_app) fn take_given(ctx: &Context) -> bool {
    ctx.with_plugin(|p: &mut TypedFirst| std::mem::take(&mut p.given)).unwrap_or(false)
}

/// The field of the page that has the caret now.
fn typing(ctx: &Context) -> Option<Id> {
    ctx.data(|d| d.get_temp::<Id>(key())).filter(|id| ctx.memory(|m| m.has_focus(*id)))
}

/// Whether `event` presses something that is not `field`. `later` are the
/// events behind it in the same frame.
fn presses_another(ctx: &Context, field: Id, event: &Event, later: &[Event]) -> bool {
    match event {
        Event::AccessKitActionRequest(r) => {
            r.target_node != field.accesskit_id()
                && !matches!(
                    r.action,
                    Action::ScrollIntoView | Action::ScrollDown | Action::ScrollUp | Action::ScrollLeft | Action::ScrollRight | Action::ScrollToPoint | Action::SetScrollOffset
                )
        }
        // A press alone ends the field in its own frame, before its release.
        Event::PointerButton { pos, pressed: true, .. } => {
            outside(ctx, field, *pos) && later.iter().any(|e| matches!(e, Event::PointerButton { pressed: false, .. }))
        }
        _ => false,
    }
}

fn outside(ctx: &Context, field: Id, pos: Pos2) -> bool {
    ctx.read_response(field).is_some_and(|r| !r.rect.contains(pos))
}

impl egui::Plugin for TypedFirst {
    fn debug_name(&self) -> &'static str {
        "typed first"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut events = std::mem::take(&mut self.held);
        events.append(&mut input.events);
        let ended = std::mem::take(&mut self.ended);
        self.given |= ended;
        if !ended
            && let Some(field) = typing(ctx)
            && let Some(at) = (0..events.len()).find(|&i| events.get(i).is_some_and(|e| presses_another(ctx, field, e, events.get(i + 1..).unwrap_or_default())))
        {
            self.held = events.split_off(at);
            // Text that came before the press gets to the field first.
            self.end = (at == 0).then_some(field);
        }
        input.events = events;
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        if let Some(field) = self.end.take() {
            ui.memory_mut(|m| m.surrender_focus(field));
            self.ended = true;
        }
        if !self.held.is_empty() {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "fields_typed_first_tests.rs"]
mod tests;
