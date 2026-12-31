//! #9761: a row of the Library menu for a library whose window is open brings that window to the
//! front and changes nothing in it: no draft, typed note or retargeting is lost.
//! Gate map: covers ui::egui_app::panes (library_menu).
//! Provenance: our own tests over our own menu; no vendor material.

use super::super::structural::painted;
use super::*;
use panes::library_menu::Library;
use crate::egui_app::browser_pane::cut_recipe_dialog::{APPLY_TITLE, SAVE_TITLE, open_save, set_test_library_path};

fn row(h: &mut H, library: Library) {
    // The real click on the Library button and on the row (an open window does not take the pointer).
    let label = panes::library_menu::WINDOWS.iter().find(|w| w.library == library).map_or("", |w| w.row);
    h.get_by_role_and_label(Role::Button, panes::library_menu::LIBRARY_MENU).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(4);
}

fn shell_with_library(tag: &str) -> H {
    let dir = std::env::temp_dir().join(format!("camcraft-9761-open-{tag}-{}", std::process::id()));
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    set_test_library_path(&h.ctx, camcraft_app::cut_recipe::library_path(&dir));
    h.run_steps(3);
    h
}

#[test]
fn the_fixtures_row_leaves_an_open_fixture_dialog_as_it_is() {
    let mut h = shell_with_library("fix");
    h.state_mut().state.open_fixture_library_save(String::new());
    h.run_steps(3);
    let before = h.state().state.fixture_lib.clone();
    assert!(matches!(before, Some(crate::state::FixtureLibDialog::Save(_))), "a Save dialog is open");
    row(&mut h, Library::Fixtures);
    assert_eq!(h.state().state.fixture_lib, before, "the dialog is the same: no Insert dialog over it");
}

#[test]
fn the_cut_recipes_row_leaves_an_open_save_dialog_as_it_is() {
    let mut h = shell_with_library("rec");
    open_save(&h.ctx, "Contour1");
    h.run_steps(3);
    assert!(painted(&h).iter().any(|(t, _)| t == SAVE_TITLE), "the Save window is open");
    row(&mut h, Library::Recipes);
    assert!(painted(&h).iter().any(|(t, _)| t == SAVE_TITLE), "the Save window is still open");
    assert!(!painted(&h).iter().any(|(t, _)| t == APPLY_TITLE), "no Apply window took its place");
}

/// The other door of Apply Cut Recipe (the Browser's menu of a setup) leaves an open Save dialog as
/// it is too: the guard is in `open_apply`, not only in the row.
#[test]
fn the_apply_door_of_the_browser_leaves_an_open_save_dialog_as_it_is() {
    let mut h = shell_with_library("door");
    open_save(&h.ctx, "Contour1");
    h.run_steps(3);
    assert!(painted(&h).iter().any(|(t, _)| t == SAVE_TITLE), "the Save window is open");
    super::super::operation_context_menu::from_setup_menu(&mut h, "Add to the program", "Apply Cut Recipe\u{2026}");
    assert!(painted(&h).iter().any(|(t, _)| t == SAVE_TITLE), "the Save window is still open");
    assert!(!painted(&h).iter().any(|(t, _)| t == APPLY_TITLE), "no Apply window took its place");
}

#[test]
fn the_machines_and_posts_rows_keep_the_setup_of_an_open_window() {
    let mut h = shell_with_library("win");
    h.get_by_role_and_label(Role::Button, "Setup").click();
    h.run_steps(3);
    for library in [Library::Machines, Library::Posts] {
        let machines = library == Library::Machines;
        let get = |h: &H| if machines { h.state().state.machines_pane.window.clone() } else { h.state().state.post_window.clone() };
        let now = camcraft_app::setup::active(&h.state().state.world);
        row(&mut h, library);
        let opened = get(&h);
        assert_eq!(opened, now, "the window opens for the active setup");
        h.state_mut().state.pending.push_back(crate::state::CommandKind::AddSetup { carry: false });
        h.run_steps(3);
        assert_ne!(camcraft_app::setup::active(&h.state().state.world), now, "another setup is active");
        row(&mut h, library);
        assert_eq!(get(&h), opened, "the row does not move the open window to the other setup");
    }
}

#[test]
fn the_tools_row_leaves_an_open_tool_library_as_it_is() {
    let mut h = shell_with_library("tools");
    h.state_mut().state.open_tool_library();
    h.state_mut().state.tool_search = "typed".into();
    h.run_steps(3);
    row(&mut h, Library::Tools);
    assert!(h.state().state.tool_library.is_some() && h.state().state.tool_search == "typed", "the library and its search stay");
}
