//! #6294: "Delete from My library" asks first. A click opens the kit decision
//! prompt (a named confirm, no default answer); only the named
//! confirm deletes the library entry. Enter, Enter deletes nothing; Escape
//! drops only the question and keeps the dialog.
//! Provenance: our own tests of the prompt pattern of #6176; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::super::tool_library_editor::{H, click_window_button, library_window};
use super::{done, lib_dir, lib_file, open_library, pick, shell, shows, user_holder};
use crate::egui_app::tool_library_dialog::components;
use camcraft_app::component_library::store;

const NAME: &str = "My BT40 holder";
const CONFIRM: &str = "Delete My BT40 holder";

/// A library window with one user holder picked and "Delete from My
/// library" clicked once.
fn clicked(test: &str) -> (H, std::path::PathBuf) {
    let dir = lib_dir(test);
    if let Err(e) = store::save(&lib_file(&dir), &[user_holder("user:holder:Mine", NAME)]) {
        panic!("library file: {e}");
    }
    let mut h = shell(&dir);
    open_library(&mut h);
    pick(&mut h, "user:holder:Mine");
    click_window_button(&mut h, components::DELETE_LIB);
    (h, dir)
}

fn kept(dir: &std::path::Path) -> bool {
    store::load(&lib_file(dir)).is_ok_and(|v| v.iter().any(|c| c.component.name() == NAME))
}

fn key(h: &mut H, k: egui::Key) {
    h.input_mut().events.push(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(3);
}

fn asking(h: &H) -> bool {
    h.query_by_label(CONFIRM).is_some()
}

#[test]
fn one_click_asks_and_deletes_nothing() {
    let (h, dir) = clicked("click");
    assert!(kept(&dir), "one click deleted the library entry");
    assert!(asking(&h), "the click opens the prompt, whose confirm names the component");
    assert!(shows(&h, NAME));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cancel_keeps_the_entry_and_the_dialog() {
    let (mut h, dir) = clicked("cancel");
    h.get_all_by_label("Cancel").last().expect("the prompt's Cancel").click();
    h.run_steps(3);
    assert!(!asking(&h) && kept(&dir));
    assert!(h.state().state.tool_library.is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_named_confirm_deletes_in_no_undo_step() {
    let (mut h, dir) = clicked("confirm");
    let before = done(&h);
    h.get_by_label(CONFIRM).click();
    h.run_steps(3);
    assert!(!kept(&dir), "the confirm deleted the entry");
    assert!(!asking(&h));
    assert_eq!(done(&h), before, "a library file write is not a document undo step");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enter_enter_deletes_nothing() {
    let (mut h, dir) = clicked("enter");
    key(&mut h, egui::Key::Enter);
    key(&mut h, egui::Key::Enter);
    assert!(kept(&dir), "Enter, Enter deleted the entry");
    assert!(asking(&h), "Enter answers nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escape_drops_only_the_question() {
    let (mut h, dir) = clicked("escape");
    key(&mut h, egui::Key::Escape);
    assert!(!asking(&h), "Escape drops the question");
    assert!(h.state().state.tool_library.is_some(), "the dialog stays open");
    assert!(kept(&dir));
    assert!(library_window(&h).query_by_role_and_label(Role::Button, components::DELETE_LIB).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #6301: the kit order (the named confirm, then Cancel); the keys are
/// pinned by the Enter and Escape tests above.
#[test]
fn the_delete_prompt_keeps_the_kit_order() {
    use crate::egui_app::kit_prompt::pin::{assert_kit_order, prompt_rect};
    let (h, dir) = clicked("order");
    assert_kit_order(prompt_rect(&h.ctx, "tool-library-delete-prompt"), h.get_all_by_role(Role::Button), &[CONFIRM, "Cancel"]);
    let _ = std::fs::remove_dir_all(&dir);
}
