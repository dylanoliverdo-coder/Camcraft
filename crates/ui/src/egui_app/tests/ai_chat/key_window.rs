//! #5958: the API key entry draws through the kit's `Window`. Save key
//! and Cancel key entry stand in its footer; Enter never saves; Escape and
//! the title row's close drop the draft and store nothing.
//! Provenance: our own tests over our own shell; no vendor material.
//! Gate map (#5958): covers ui::egui_app::ai_chat::settings_panel,
//! ui::egui_app::kit_window.

use super::settings::{open_editor, settle, setup_harness};
use super::*;
use egui_kittest::kittest::NodeT;

const TITLE: &str = "Set API key";
const DRAFT: &str = "placeholder-window-not-a-key";

fn window_rect(h: &Harness<'static, ShellUi>) -> Option<egui::Rect> {
    h.query_all_by_role(Role::Window).find(|n| n.accesskit_node().label().as_deref() == Some(TITLE)).map(|n| n.rect())
}

fn button_in_window(h: &Harness<'static, ShellUi>, label: &str) -> bool {
    let Some(rect) = window_rect(h) else { return false };
    h.query_all_by_role_and_label(Role::Button, label).any(|b| rect.expand(1.0).contains_rect(b.rect()))
}

#[test]
fn the_key_entry_is_a_kit_window_with_its_answers_in_the_footer() {
    let (mut h, _) = setup_harness();
    open_editor(&mut h);
    assert!(window_rect(&h).is_some(), "the key entry is a window named {TITLE:?}");
    for label in ["Save key", "Cancel key entry", crate::egui_app::layout::KIT_CLOSE] {
        assert!(button_in_window(&h, label), "the window has {label:?}");
    }
}

/// The key's text field: the node named "API key" that is not its label.
fn field<'h>(h: &'h Harness<'static, ShellUi>) -> egui_kittest::Node<'h> {
    h.query_all_by_label("API key").find(|n| n.accesskit_node().role() != Role::Label).unwrap_or_else(|| panic!("no API key field"))
}

#[test]
fn enter_in_the_key_field_never_saves_the_key() {
    let (mut h, backend) = setup_harness();
    open_editor(&mut h);
    field(&h).click();
    h.run_steps(2);
    field(&h).type_text(DRAFT);
    h.run_steps(2);
    assert_eq!(h.state().state.ai_chat.settings.draft, DRAFT, "the field took the draft");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.state().state.ai_chat.settings.editing, "Enter leaves the entry open");
    assert!(backend.stored.lock().expect("stored").is_none(), "Enter stored no key");
}

#[test]
fn escape_drops_the_draft_and_stores_nothing() {
    let (mut h, backend) = setup_harness();
    open_editor(&mut h);
    h.state_mut().state.ai_chat.settings.draft = DRAFT.into();
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let settings = &h.state().state.ai_chat.settings;
    assert!(!settings.editing, "Escape closes the entry");
    assert!(settings.draft.is_empty(), "Escape drops the draft");
    assert!(backend.stored.lock().expect("stored").is_none(), "Escape stored no key");
    assert!(window_rect(&h).is_none(), "the window is gone");
}

#[test]
fn the_title_row_close_drops_the_draft_and_stores_nothing() {
    let (mut h, backend) = setup_harness();
    open_editor(&mut h);
    h.state_mut().state.ai_chat.settings.draft = DRAFT.into();
    h.run_steps(2);
    let Some(rect) = window_rect(&h) else { panic!("the key entry is not open") };
    h.get_all_by_role_and_label(Role::Button, crate::egui_app::layout::KIT_CLOSE)
        .find(|b| rect.expand(1.0).contains_rect(b.rect()))
        .unwrap_or_else(|| panic!("no close button in the window"))
        .click();
    settle(&mut h);
    let settings = &h.state().state.ai_chat.settings;
    assert!(!settings.editing, "the close button closes the entry");
    assert!(settings.draft.is_empty(), "the close button drops the draft");
    assert!(backend.stored.lock().expect("stored").is_none(), "closing stored no key");
}

#[test]
fn escape_with_the_key_field_focused_closes_and_drops_the_draft() {
    let (mut h, backend) = setup_harness();
    open_editor(&mut h);
    field(&h).click();
    h.run_steps(2);
    field(&h).type_text(DRAFT);
    h.run_steps(2);
    assert_eq!(h.state().state.ai_chat.settings.draft, DRAFT, "the field took the draft");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let settings = &h.state().state.ai_chat.settings;
    assert!(!settings.editing, "Escape in the field closes the entry");
    assert!(settings.draft.is_empty(), "Escape drops the draft");
    assert!(backend.stored.lock().expect("stored").is_none(), "Escape stored no key");
}

#[test]
fn hiding_the_ai_pane_drops_the_typed_key() {
    let (mut h, backend) = setup_harness();
    open_editor(&mut h);
    h.state_mut().state.ai_chat.settings.draft = DRAFT.into();
    h.run_steps(2);
    // The View door's menu stands behind the entry: hide the pane the way
    // that door does, through the dock.
    h.state_mut().dock.apply(crate::state::LayoutRequest::Toggle(crate::state::Panel::AiChat));
    h.run_steps(2);
    let settings = &h.state().state.ai_chat.settings;
    assert!(!settings.editing, "the entry closes with its pane");
    assert!(settings.draft.is_empty(), "the typed key is not kept out of sight");
    assert!(backend.stored.lock().expect("stored").is_none(), "hiding stored no key");
}

/// Escape closes the top one of Tips and the key entry, never both.
#[test]
fn escape_closes_only_the_top_of_tips_and_the_key_entry() {
    // Tips opened last: it is on top.
    let (mut h, _) = setup_harness();
    open_editor(&mut h);
    h.state_mut().state.ai_chat.settings.draft = DRAFT.into();
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().state.tips_open, "Escape closes Tips, the top window");
    let settings = &h.state().state.ai_chat.settings;
    assert!(settings.editing && settings.draft == DRAFT, "the key entry under it stays, with its draft");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().state.ai_chat.settings.editing, "the next Escape closes the key entry");

    // The key entry opened last: it is on top.
    let (mut h, _) = setup_harness();
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    open_editor(&mut h);
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().state.ai_chat.settings.editing, "Escape closes the key entry, the top window");
    assert!(h.state().state.tips_open, "Tips under it stays open");
}
