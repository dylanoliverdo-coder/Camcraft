//! #6941: the Measure tool (#5176) is a named command - its own labelled row
//! in the Display menu, an entry of Search commands, and the bare `I` key -
//! instead of a blank icon button at the end of the "Look at a face" row.
//! Gate map: covers ui::egui_app::display_menu, ui::egui_app::panes::table, ui::measure_pick.
//! Provenance: our own tests over our own menu and command table; no vendor material.

use egui_kittest::kittest::{NodeT, Queryable};

use super::panes::Cmd;
use super::*;
use crate::egui_app::display_menu as menu;

fn open_menu() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run();
    let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
    click_viewport(&mut h, p);
    assert!(h.state().state.display_menu_open, "a press on Display opens the menu");
    h
}

fn press_i(h: &mut Harness<'static, State>, mods: Modifiers) {
    h.input_mut().events.push(Event::ModifiersChanged(mods));
    h.input_mut().events.push(Event::Key { key: Key::I, physical_key: None, pressed: true, repeat: false, modifiers: mods });
    h.run();
}

#[test]
fn measure_is_a_labelled_display_menu_row_that_shows_it_is_armed() {
    let mut h = open_menu();
    // One node carries the name: the row itself, no second icon button.
    let rows: Vec<_> = h.query_all_by_label(menu::MEASURE).collect();
    assert_eq!(rows.len(), 1, "one Measure entry in the menu");
    let row = h.get_by_label(menu::MEASURE);
    assert_eq!(row.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False), "a check row, off");
    // The row shows its key, as the command table binds it.
    let painted: Vec<String> = super::structural::painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(painted.iter().any(|t| t == menu::MEASURE_KEY), "the row names its key: {painted:?}");
    h.get_by_label(menu::MEASURE).click();
    h.run_steps(2);
    assert!(crate::measure_pick::collecting(&h.state().state), "the row arms the tool");
    assert!(!h.state().state.display_menu_open, "the menu moves away for the click in the view");
    assert!(h.state().state.pending.is_empty(), "Measure is view state, never a command");
    // Opened again, the row reads armed; a second pick closes the tool.
    let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
    click_viewport(&mut h, p);
    assert_eq!(checked_measure(&h), Some(egui::accesskit::Toggled::True), "the row shows the tool armed");
    h.get_by_label(menu::MEASURE).click();
    h.run_steps(2);
    assert!(!crate::measure_pick::collecting(&h.state().state), "a second pick closes the tool");
}

fn checked_measure(h: &Harness<'static, ShellUi>) -> Option<egui::accesskit::Toggled> {
    h.get_by_label(menu::MEASURE).accesskit_node().toggled()
}

#[test]
fn bare_i_arms_and_closes_measure_and_ctrl_i_still_imports() {
    let mut h = Harness::builder().with_size(Vec2::new(400.0, 200.0)).build_ui_state(shortcuts_only, State::new());
    h.run();
    press_i(&mut h, Modifiers::NONE);
    assert!(crate::measure_pick::collecting(h.state()), "I arms Measure");
    press_i(&mut h, Modifiers::NONE);
    assert!(!crate::measure_pick::collecting(h.state()), "I again closes it");
    assert!(h.state().pending.is_empty(), "the key queues no command");
    press_i(&mut h, Modifiers::COMMAND);
    assert!(!crate::measure_pick::collecting(h.state()), "Ctrl+I must not arm Measure");
    assert!(h.state().pending.iter().any(|c| matches!(c, CommandKind::OpenModelDialog)), "Ctrl+I keeps the model import");
}

#[test]
fn bare_i_types_into_a_text_field_instead_of_arming_measure() {
    let mut h = Harness::builder().with_size(Vec2::new(400.0, 200.0)).build_ui_state(shortcuts_with_field, State::new());
    h.run();
    h.run();
    press_i(&mut h, Modifiers::NONE);
    assert!(!crate::measure_pick::collecting(h.state()), "a focused text field keeps the key");
}

#[test]
fn search_commands_finds_measure_with_its_key_and_runs_it() {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run();
    for q in ["measure", "measure features"] {
        let found = panes::search_hits(&h.state().state, q);
        let hit = found.iter().find(|x| x.cmd == Cmd::Measure).unwrap_or_else(|| panic!("{q}: {found:?}"));
        assert_eq!(hit.key, menu::MEASURE_KEY, "Search commands shows the key of the menu row");
        assert!(hit.live, "Measure runs from search");
    }
    let view = &mut h.state_mut().state.ribbon_view;
    view.open_search();
    view.search = "measure".to_owned();
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(crate::measure_pick::collecting(&h.state().state), "Enter ran Measure through the same dispatch");
}
