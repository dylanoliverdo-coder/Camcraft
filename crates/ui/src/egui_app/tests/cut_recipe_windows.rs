//! #6301: the cut recipe windows keep the kit order and the keys. The Save
//! and Apply windows have their buttons in the kit footer; the Replace and
//! Delete questions are kit prompts that name the recipe. Enter answers
//! nothing, Escape and Cancel drop only the question, and only a click on
//! the named button writes the library file.
//! Provenance: original UI tests over the shell and a temporary recipe library.
//!
//! Gate map: covers ui::egui_app::browser_pane::cut_recipe_dialog and ui::egui_app::kit_prompt.

use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::operation::{OpType, seed_params};
use egui::accesskit::Role;

use super::{Harness, Queryable, ShellUi};
use super::{click_save_dialog_button, enter_recipe_name, enter_text, from_context_menu, from_setup_menu, kit_window, recipe_harness};
use crate::egui_app::browser_pane::cut_recipe_dialog::prompts::{DELETE_ID, REPLACE_ID};
use crate::egui_app::browser_pane::cut_recipe_dialog::{APPLY_TITLE, SAVE_TITLE};
use crate::egui_app::kit_prompt::pin::{assert_kit_order, prompt_rect};

/// Click the button `label` that stands inside the prompt `id`: the Cancel
/// of the prompt, not the Cancel of the window under it.
pub(super) fn click_prompt(h: &mut Harness<'static, ShellUi>, id: &str, label: &str) {
    let modal = prompt_rect(&h.ctx, id);
    // The window under the prompt can have a button of the same label: the
    // prompt is drawn after it, so its button is the last one inside.
    h.get_all_by_role_and_label(Role::Button, label)
        .rfind(|b| modal.contains_rect(b.rect()))
        .unwrap_or_else(|| panic!("button {label:?} in the prompt {id:?}"))
        .click();
    h.run_steps(3);
}

/// The buttons of the prompt window titled `title`, not those of the window under it.
fn prompt_buttons<'a>(h: &'a Harness<'static, ShellUi>, id: &str, count: usize) -> Vec<egui_kittest::Node<'a>> {
    let modal = prompt_rect(&h.ctx, id);
    let inside: Vec<_> = h.get_all_by_role(Role::Button).filter(|b| modal.contains_rect(b.rect())).collect();
    // The window under the prompt has a Cancel of its own: it comes first.
    let skip = inside.len().saturating_sub(count);
    inside.into_iter().skip(skip).collect()
}

fn press(h: &mut Harness<'static, ShellUi>, key: egui::Key) {
    h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(3);
}

fn recipe(name: &str, tool: &str) -> CutRecipe {
    CutRecipe { name: name.into(), tool: tool.into(), material: None, params: seed_params(OpType::Contour.ordinal()), spindle_rpm: None, open_feeds: Default::default()}
}

fn names(library: &std::path::Path) -> Vec<String> {
    cut_recipe::load(library).expect("library").into_iter().map(|r| r.name).collect()
}

/// A shell with the Replace question open over the Save window.
fn replace_pending(tag: &str) -> (Harness<'static, ShellUi>, std::path::PathBuf, CutRecipe) {
    let (mut h, library) = recipe_harness(tag);
    let stored = recipe("Finish block", "Previous tool");
    cut_recipe::add(&library, stored.clone(), false).expect("stored recipe");
    from_context_menu(&mut h, "Browser: Contour1", "Save as Cut Recipe");
    enter_recipe_name(&mut h, "Finish block");
    click_save_dialog_button(&mut h, "Save");
    (h, library, stored)
}

fn apply_open(tag: &str, recipes: &[CutRecipe]) -> (Harness<'static, ShellUi>, std::path::PathBuf) {
    let (mut h, library) = recipe_harness(tag);
    for r in recipes {
        cut_recipe::add(&library, r.clone(), false).expect("recipe");
    }
    from_setup_menu(&mut h, "Add to the program", "Apply Cut Recipe…");
    (h, library)
}

#[test]
fn the_save_window_keeps_the_kit_footer_order() {
    let (mut h, library) = recipe_harness("order-save");
    from_context_menu(&mut h, "Browser: Contour1", "Save as Cut Recipe");
    enter_recipe_name(&mut h, "Finish block");
    let window = kit_window(&h, SAVE_TITLE).expect("the save window").rect();
    assert_kit_order(window, h.get_all_by_role(Role::Button), &["Save", "Cancel"]);
    click_save_dialog_button(&mut h, "Cancel");
    h.run_steps(3);
    assert!(kit_window(&h, SAVE_TITLE).is_none(), "Cancel closes the window");
    assert!(!library.exists(), "Cancel saves nothing");
}

#[test]
fn the_replace_question_keeps_the_kit_order_and_keys() {
    let (mut h, library, stored) = replace_pending("order-replace");
    assert_kit_order(prompt_rect(&h.ctx, REPLACE_ID), prompt_buttons(&h, REPLACE_ID, 2), &["Replace Finish block", "Cancel"]);
    assert!(h.query_by_role_and_label(Role::Button, "Replace").is_none(), "no bare Replace");
    // Enter answers nothing: the stored recipe stays and the question stays.
    press(&mut h, egui::Key::Enter);
    assert_eq!(cut_recipe::load(&library).expect("library"), std::slice::from_ref(&stored), "Enter replaced nothing");
    assert!(h.ctx.memory(|m| m.area_rect(egui::Id::unique(REPLACE_ID))).is_some(), "the question stays after Enter");
    // Escape drops only the question: the window stays, the file stays.
    press(&mut h, egui::Key::Escape);
    assert_eq!(cut_recipe::load(&library).expect("library"), std::slice::from_ref(&stored), "Escape replaced nothing");
    assert!(kit_window(&h, SAVE_TITLE).is_some(), "Escape closes only the question");
    assert!(h.query_by_role_and_label(Role::Button, "Replace Finish block").is_none(), "the question is gone");
    // The named button writes.
    click_save_dialog_button(&mut h, "Save");
    click_prompt(&mut h, REPLACE_ID, "Replace Finish block");
    assert_ne!(cut_recipe::load(&library).expect("library"), [stored], "the named button replaced it");
    assert!(kit_window(&h, SAVE_TITLE).is_none(), "the window closes after the replace");
}

#[test]
fn the_apply_window_keeps_the_kit_footer_order() {
    let (h, _library) = apply_open("order-apply", &[recipe("Alpha", "T1")]);
    let window = kit_window(&h, APPLY_TITLE).expect("the apply window").rect();
    assert_kit_order(window, h.get_all_by_role(Role::Button), &["Apply to Stock", "Apply to Current Pick", "Cancel"]);
}

#[test]
fn the_delete_question_keeps_the_kit_order_and_keys() {
    let (mut h, library) = apply_open("delete", &[recipe("Alpha", "T1"), recipe("Beta", "T2")]);
    h.get_by_label("Alpha").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Delete…").click();
    h.run_steps(3);
    assert_kit_order(prompt_rect(&h.ctx, DELETE_ID), prompt_buttons(&h, DELETE_ID, 2), &["Delete Alpha", "Cancel"]);
    press(&mut h, egui::Key::Enter);
    assert_eq!(names(&library), ["Alpha", "Beta"], "Enter deleted nothing");
    press(&mut h, egui::Key::Escape);
    assert_eq!(names(&library), ["Alpha", "Beta"], "Escape deleted nothing");
    assert!(kit_window(&h, APPLY_TITLE).is_some(), "Escape closes only the question");
    assert!(h.query_by_role_and_label(Role::Button, "Delete Alpha").is_none(), "the question is gone");
    // Cancel keeps it too.
    h.get_by_role_and_label(Role::Button, "Delete…").click();
    h.run_steps(3);
    click_prompt(&mut h, DELETE_ID, "Cancel");
    assert_eq!(names(&library), ["Alpha", "Beta"], "Cancel deleted nothing");
    // Only the named button deletes.
    h.get_by_role_and_label(Role::Button, "Delete…").click();
    h.run_steps(3);
    click_prompt(&mut h, DELETE_ID, "Delete Alpha");
    assert_eq!(names(&library), ["Beta"]);
    assert!(h.query_by_label("Alpha").is_none(), "the list reloads without it");
}

#[test]
fn rename_asks_for_the_new_name_and_never_replaces() {
    let (mut h, library) = apply_open("rename", &[recipe("Alpha", "T1"), recipe("Beta", "T2")]);
    h.get_by_label("Alpha").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Rename…").click();
    h.run_steps(3);
    let window = kit_window(&h, APPLY_TITLE).expect("the apply window").rect();
    assert_kit_order(window, h.get_all_by_role(Role::Button), &["Rename", "Cancel"]);
    // A name that another recipe has is refused by name; the file stays.
    enter_text(&mut h, "New name", "Beta");
    h.get_by_role_and_label(Role::Button, "Rename").click();
    h.run_steps(3);
    assert_eq!(names(&library), ["Alpha", "Beta"], "a rename never replaces");
    assert!(h.query_by_label_contains("Beta").is_some(), "the refusal names the recipe");
    // A free name renames.
    enter_text(&mut h, "New name", "Gamma");
    h.get_by_role_and_label(Role::Button, "Rename").click();
    h.run_steps(3);
    assert_eq!(names(&library), ["Gamma", "Beta"]);
    // Cancel while renaming drops only the typed name.
    h.get_by_label("Gamma").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Rename…").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(kit_window(&h, APPLY_TITLE).is_some(), "Cancel drops only the rename");
    assert!(h.query_by_role_and_label(Role::Button, "Apply to Stock").is_some(), "the list is back");
    assert_eq!(names(&library), ["Gamma", "Beta"]);
}

#[test]
fn delete_in_the_cut_recipe_window_keeps_the_selection_behind_it() {
    // Opened via Operations > Apply Cut Recipe… (Cmd::ApplyCutRecipe, #10065).
    let (mut h, _library) = recipe_harness("delete-key-cmd");
    h.state_mut().state.select(Some("Contour1"));
    h.run_steps(2);
    crate::egui_app::panes::run_cmd(crate::egui_app::panes::Cmd::ApplyCutRecipe, &mut h.state_mut().state);
    h.run_steps(3);
    assert!(kit_window(&h, APPLY_TITLE).is_some(), "Cmd::ApplyCutRecipe opens the window");
    press(&mut h, egui::Key::Delete);
    assert_eq!(h.state().state.selected_names(), ["Contour1"], "Delete must keep Contour1 selected");
    assert!(
        camcraft_app::setup::operation_order(&h.state().state.world).iter().any(|(n, _)| n == "Contour1"),
        "Delete must not remove Contour1 behind the Cut recipes window"
    );
    let status = h.state().state.status.to_string();
    assert!(status.contains("Cut recipes"), "status should name Cut recipes: {status}");

    // Opened via the Browser setup context menu (#10065).
    let (mut h, _library) = recipe_harness("delete-key-menu");
    h.state_mut().state.select(Some("Contour1"));
    h.run_steps(2);
    from_setup_menu(&mut h, "Add to the program", "Apply Cut Recipe…");
    let before = h.state().state.selected_names();
    assert!(kit_window(&h, APPLY_TITLE).is_some(), "setup menu opens the window");
    press(&mut h, egui::Key::Delete);
    assert_eq!(h.state().state.selected_names(), before, "Delete must keep the selection behind the menu-opened window");
    assert!(
        camcraft_app::setup::operation_order(&h.state().state.world).iter().any(|(n, _)| n == "Contour1"),
        "Delete must not remove Contour1 behind the menu-opened Cut recipes window"
    );
    let status = h.state().state.status.to_string();
    assert!(status.contains("Cut recipes"), "status should name Cut recipes: {status}");
}
