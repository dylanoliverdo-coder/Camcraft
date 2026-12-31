//! #5957: the Viewport toolbar page draws on the kit's settings blocks and
//! buttons. Its rows stay in the order of the bar, a button moves, adds and
//! removes at once, Cancel and Esc put the set back, Apply and OK keep it.
//! Gate map: covers ui::egui_app::settings_toolbar, ui::egui_app::settings_window.
//! Provenance: our own tests over our own page; no vendor material.

use super::*;
use crate::egui_app::viewport_bar::{Nav, label};
use crate::egui_app::viewport_toolbar::{self as bar, CATALOGUE, DEFAULT};

/// The bar's buttons as the page lists them, top to bottom: the row labels
/// that stand left of a Remove button.
fn listed(h: &H) -> Vec<Nav> {
    let mut rows: Vec<(f32, Nav)> = bar::items(&h.state().state)
        .into_iter()
        .map(|k| (in_window(h, label(k), Role::Label).rect().top(), k))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, k)| k).collect()
}

/// The node of `text` with `role` that stands inside the window (the shell's
/// own toolbar holds buttons of the same names).
fn in_window<'a>(h: &'a H, text: &'a str, role: Role) -> egui_kittest::Node<'a> {
    let window = solidcraft_ui_registry::rect_of("settings:window").expect("the kit publishes the window");
    h.query_all_by_role_and_label(role, text)
        .find(|n| window.contains_rect(n.rect()))
        .unwrap_or_else(|| panic!("{text} inside the window"))
}

/// The buttons of `text` inside the window.
fn buttons<'a>(h: &'a H, text: &'a str) -> Vec<egui_kittest::Node<'a>> {
    let window = solidcraft_ui_registry::rect_of("settings:window").expect("the kit publishes the window");
    h.query_all_by_role_and_label(Role::Button, text).filter(|n| window.contains_rect(n.rect())).collect()
}

fn count(h: &H, text: &str) -> usize {
    buttons(h, text).len()
}

fn remove_first(h: &mut H) {
    buttons(h, "Remove").first().expect("a Remove row").click_accesskit();
    h.run_steps(3);
}

#[test]
fn the_page_lists_the_bar_in_order_with_its_row_buttons() {
    let dir = temp_dir("toolbar-order");
    let h = open_on(&dir, Section::Toolbar);
    let items = bar::items(&h.state().state);
    assert_eq!(listed(&h), items, "every button of the bar has its row, in the bar's order");
    assert_eq!(count(&h, "Remove"), items.len(), "one Remove for each row");
    assert_eq!(count(&h, "Left"), items.len() - 1, "the first row has no Left");
    assert_eq!(count(&h, "Right"), items.len() - 1, "the last row has no Right");
    for kind in CATALOGUE.into_iter().filter(|k| !items.contains(k)) {
        assert!(count(&h, label(kind)) == 1, "{kind:?} can be added");
    }
    for kind in &items {
        assert!(count(&h, label(*kind)) == 0, "{kind:?} is on the bar: no add button");
    }
}

#[test]
fn a_move_changes_the_row_order_and_cancel_puts_it_back() {
    let dir = temp_dir("toolbar-move");
    let mut h = open_on(&dir, Section::Toolbar);
    let before = bar::items(&h.state().state);
    buttons(&h, "Right").first().expect("a Right row").click_accesskit();
    h.run_steps(3);
    let moved = bar::items(&h.state().state);
    assert_eq!((moved[0], moved[1]), (before[1], before[0]), "the first button moved one place right");
    assert_eq!(listed(&h), moved, "the rows follow the new order");
    super::press(&mut h, settings::CANCEL);
    assert_eq!(bar::items(&h.state().state), before, "Cancel puts the order back");
    assert!(prefs::load(&dir.join(prefs::FILE_NAME)).0.viewport_toolbar.is_none(), "nothing was written");
}

#[test]
fn ok_keeps_a_removal_and_apply_moves_the_snapshot() {
    let dir = temp_dir("toolbar-keep");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Toolbar);
    let n = bar::items(&h.state().state).len();
    remove_first(&mut h);
    assert_eq!(bar::items(&h.state().state).len(), n - 1, "the row is gone at once");
    assert!(prefs::load(&file).0.viewport_toolbar.is_none(), "held until Apply or OK");
    super::apply(&mut h);
    assert_eq!(prefs::load(&file).0.viewport_toolbar.map(|l| l.len()), Some(n - 1), "Apply writes it");
    remove_first(&mut h);
    super::press(&mut h, settings::CANCEL);
    assert_eq!(bar::items(&h.state().state).len(), n - 1, "Cancel keeps what Apply wrote, drops the later removal");
    let mut h = open_on(&dir, Section::Toolbar);
    remove_first(&mut h);
    super::press(&mut h, settings::OK);
    assert_eq!(prefs::load(&file).0.viewport_toolbar.map(|l| l.len()), Some(n - 2), "OK writes it");
    assert!(!window_open(&h), "OK closes the window");
}

#[test]
fn escape_is_cancel_on_the_toolbar_page() {
    let dir = temp_dir("toolbar-escape");
    let mut h = open_on(&dir, Section::Toolbar);
    let before = bar::items(&h.state().state);
    remove_first(&mut h);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!window_open(&h), "Esc closes the window");
    assert_eq!(bar::items(&h.state().state), before, "Esc is Cancel");
}

#[test]
fn a_full_bar_disables_the_add_buttons_and_says_why() {
    let dir = temp_dir("toolbar-full");
    let mut h = open_on(&dir, Section::Toolbar);
    let full: Vec<Nav> = CATALOGUE.into_iter().take(bar::MAX_ITEMS).collect();
    bar::set(&mut h.state_mut().state, &full);
    h.run_steps(3);
    let rest = CATALOGUE.into_iter().find(|k| !full.contains(k)).expect("a button off the bar");
    let add = buttons(&h, label(rest)).pop().expect("the add button");
    assert!(add.accesskit_node().is_disabled(), "no room: the add button is disabled");
    assert!(h.query_by_label_contains("remove one to add another").is_some(), "the page says why");
}

#[test]
fn restore_page_defaults_brings_the_default_rows_back() {
    let dir = temp_dir("toolbar-reset");
    let mut h = open_on(&dir, Section::Toolbar);
    remove_first(&mut h);
    assert!(!bar::is_default(&h.state().state));
    super::press(&mut h, settings::RESET);
    assert!(bar::is_default(&h.state().state));
    assert_eq!(listed(&h), DEFAULT.to_vec(), "the rows are the default set again");
}

#[test]
fn the_search_finds_the_blocks_by_name() {
    let dir = temp_dir("toolbar-search");
    let mut h = open_on(&dir, Section::Appearance);
    h.event(egui::Event::Text("add a button".into()));
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.settings.section, Section::Toolbar as usize, "the result opens the toolbar page");
}
