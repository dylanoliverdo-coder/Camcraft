//! #5958: the Post dialog on the kit window - which keys answer it. Enter
//! belongs to the fields and never posts or applies; Escape and the header's
//! close button close it without queueing a command.
//!
//! Provenance: our own tests over the dialog and the kit window; no vendor material.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Vec2};
use egui_kittest::kittest::Queryable;

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State};

pub(super) fn frame(ui: &mut egui::Ui, st: &mut State) {
    // The kit window draws kit faces: install them once per context (#5958).
    let fonts = egui::Id::unique("post-dialog-tests-fonts");
    if ui.ctx().data(|d| d.get_temp::<bool>(fonts)).is_none() {
        super::theme::apply(ui.ctx());
        ui.ctx().data_mut(|d| d.insert_temp(fonts, true));
    }
    super::panes::shortcuts(ui, st);
    st.drain_actions();
    super::post_dialog::window(ui.ctx(), st);
}

fn open() -> Harness<'static, State> {
    let mut state = State::new();
    state.pending.push_back(CommandKind::PostProgramDialog);
    state.drain_actions();
    let mut h = Harness::builder().with_size(Vec2::new(1100.0, 900.0)).build_ui_state(frame, state);
    h.run();
    h
}

fn press(h: &mut Harness<'static, State>, key: Key) {
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
}

/// Enter does not pick Post or Apply, with no field focused: the dialog
/// stays open and queues nothing.
#[test]
fn enter_never_posts_or_applies() {
    let mut h = open();
    let done = h.state().history.done_len();
    press(&mut h, Key::Enter);
    assert!(h.state().post_dialog.is_some(), "Enter leaves the dialog open");
    assert!(h.state().pending.is_empty(), "Enter queues no command");
    assert_eq!(h.state().history.done_len(), done, "Enter changes nothing");
}

/// The same with a text field focused (the way a user types a value and
/// presses Enter): the field keeps Enter, nothing posts or applies.
#[test]
fn enter_in_a_focused_field_never_posts_or_applies() {
    let mut h = open();
    let done = h.state().history.done_len();
    h.get_by_role_and_label(Role::TextInput, "Program number").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Program number").type_text("7");
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert!(h.state().post_dialog.is_some(), "Enter leaves the dialog open");
    assert!(h.state().pending.is_empty(), "Enter queues no command");
    assert_eq!(h.state().history.done_len(), done, "Enter changes nothing");
}

/// Escape closes the dialog and queues nothing.
#[test]
fn escape_closes_the_dialog_without_a_command() {
    let mut h = open();
    press(&mut h, Key::Escape);
    assert!(h.state().post_dialog.is_none(), "Escape closes the dialog");
    assert!(h.state().pending.is_empty(), "Escape queues no command");
}

/// The header's close button (the kit's, named by its word from the one
/// kit catalog list, `layout/kit_text.rs`, #5958) closes the dialog and
/// queues nothing.
#[test]
fn the_header_close_button_closes_the_dialog() {
    let mut h = open();
    h.get_by_role_and_label(Role::Button, crate::egui_app::layout::KIT_CLOSE).click();
    h.run_steps(3);
    assert!(h.state().post_dialog.is_none(), "the close button closes the dialog");
    assert!(h.state().pending.is_empty(), "the close button queues no command");
}

/// Cancel closes the dialog and queues nothing.
#[test]
fn cancel_closes_the_dialog_without_a_command() {
    let mut h = open();
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(h.state().post_dialog.is_none(), "Cancel closes the dialog");
    assert!(h.state().pending.is_empty(), "Cancel queues no command");
}
