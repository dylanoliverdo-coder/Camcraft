//! PR #2029: catalog filters are temporary view state and compose together.
//! Flow v2 slice 34a: the filters are the search box, the sources and the
//! check "Fits"; the categories are the group rows of the list.
//! Provenance: our own tests of the requested catalog controls.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.

use egui::accesskit::Role;
use super::*;

mod my_tools;
mod shelf;
mod tool_use;
mod tool_use_page;
mod unused;
use crate::egui_app::tool_library_dialog::list::{NO_MATCH, SEARCH};

fn catalog() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1600.0))
        .build_ui_state(frame, ShellUi::blank());
    h.run_steps(2);
    h.get_by_label("Library menu").click();
    h.run_steps(2);
    h.get_by_label("Tools…").click();
    h.run_steps(3);
    h
}

/// Open or close the group row `name`.
fn fold(h: &mut Harness<'static, ShellUi>, name: &str) {
    h.get_by_role_and_label(Role::DisclosureTriangle, name).click();
    h.run_steps(3);
}

fn search(h: &mut Harness<'static, ShellUi>, name: &str) {
    h.get_by_role_and_label(Role::TextInput, SEARCH).click();
    h.run();
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: Key::A, physical_key: None, pressed: true, repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run();
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::NONE));
    h.get_by_role_and_label(Role::TextInput, SEARCH).type_text(name);
    h.run_steps(3);
}

fn has(h: &Harness<'static, ShellUi>, name: &str) -> bool {
    h.query_all_by_label(name).next().is_some()
}

/// Each category is a group row: the first one is open, the others open on a
/// click, and a search opens each group that has a hit.
#[test]
fn the_categories_are_group_rows() {
    let mut h = catalog();
    assert!(has(&h, "EM-0600-4FL") && !has(&h, "BN-0600"), "the first group is open");
    fold(&mut h, "Ball nose");
    assert!(has(&h, "BN-0600") && has(&h, "BN-1000"));
    fold(&mut h, "Flat end mills");
    assert!(!has(&h, "EM-0600-4FL") && has(&h, "BN-0600"));
    search(&mut h, "0600");
    assert!(has(&h, "EM-0600-4FL") && has(&h, "BN-0600"), "a search opens each group with a hit");
}

#[test]
fn catalog_name_filter_ignores_case_and_matches_substrings() {
    let mut h = catalog();
    search(&mut h, "bN-06");
    assert!(has(&h, "BN-0600"));
    assert!(!has(&h, "BN-1000") && !has(&h, "EM-0600-4FL"));
}

#[test]
fn catalog_filters_apply_together_without_changing_the_document_or_history() {
    let mut h = catalog();
    let before = camcraft_app::project::save_text(&h.state().state.world).unwrap();
    search(&mut h, "0600");
    assert!(has(&h, "BN-0600") && has(&h, "EM-0600-4FL"));
    fold(&mut h, "Flat end mills");
    assert!(has(&h, "BN-0600"));
    assert!(!has(&h, "BN-1000") && !has(&h, "EM-0600-4FL"));
    assert_eq!(camcraft_app::project::save_text(&h.state().state.world).unwrap(), before);
    assert!(h.state().state.pending.is_empty());
    assert!(h.state().state.history.is_empty());
    assert!(!h.state().state.history.is_dirty());
}

#[test]
fn catalog_no_match_shows_message_and_preserves_the_catalog() {
    let mut h = catalog();
    search(&mut h, "no such tool");
    assert!(h.query_by_label(NO_MATCH).is_some());
    search(&mut h, "0600");
    assert!(h.query_by_label(NO_MATCH).is_none());
    assert!(has(&h, "BN-0600") && has(&h, "EM-0600-4FL"));
}
