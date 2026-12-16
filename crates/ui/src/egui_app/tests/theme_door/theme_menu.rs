//! #5957: the ribbon's Theme door on the kit's menu popup keeps the keys of
//! the list it replaced: Escape closes it, Home and End move to the first
//! and the last row, Enter picks. The list has no type-ahead (the kit's
//! menu has none, and the list it replaced had none).
//! Provenance: our own tests over our own shell; no vendor material.

use super::*;
use super::super::menu_acts::run_until;
use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ThemeRef;
use camcraft_app::schema::ColorVision;
use egui::accesskit::Role;

fn open_door(h: &mut Harness<'static, ShellUi>) {
    h.run();
    h.get_by_role_and_label(Role::Button, "Theme").click();
    assert!(
        run_until(h, |h| h.query_by_role_and_label(Role::CheckBox, "Tritanopia").is_some()),
        "the list opens"
    );
}

#[test]
fn escape_closes_the_door_and_changes_nothing() {
    let mut h = shell_harness();
    open_door(&mut h);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().state.ribbon_theme_open, "Escape closes the list");
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Off);
}

#[test]
fn end_and_enter_pick_the_last_row() {
    let mut h = shell_harness();
    open_door(&mut h);
    h.key_press(egui::Key::End);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!h.state().state.ribbon_theme_open, "a pick closes the list");
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Tritan, "End then Enter picks the last mode");
}

#[test]
fn home_and_enter_pick_the_first_row_and_keep_the_current_theme() {
    let mut h = shell_harness();
    open_door(&mut h);
    h.key_press(egui::Key::Home);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!h.state().state.ribbon_theme_open, "the current theme's row is a choice too: it closes the list");
    assert_eq!(theme_of(&h.state().state.session_prefs), ThemeRef::Dark);
}

#[test]
fn arrow_up_from_the_last_row_picks_the_one_before() {
    let mut h = shell_harness();
    open_door(&mut h);
    h.key_press(egui::Key::End);
    h.run_steps(2);
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Deutan, "ArrowUp moves up one row from the last");
}

#[test]
fn pressing_the_theme_button_with_the_list_open_closes_it() {
    let mut h = shell_harness();
    open_door(&mut h);
    h.get_by_role_and_label(Role::Button, "Theme").click();
    h.run_steps(4);
    assert!(!h.state().state.ribbon_theme_open, "the second press closes the list; it does not open it twice");
    assert!(h.query_by_role_and_label(Role::CheckBox, "Tritanopia").is_none(), "no list is left on screen");
}

#[test]
fn a_press_outside_the_list_closes_it() {
    let mut h = shell_harness();
    open_door(&mut h);
    let outside = egui::pos2(640.0, 600.0);
    super::super::set_pos(&mut h, outside);
    super::super::button_at(&mut h, egui::PointerButton::Primary, outside, true);
    super::super::button_at(&mut h, egui::PointerButton::Primary, outside, false);
    h.run_steps(3);
    assert!(!h.state().state.ribbon_theme_open, "an outside press closes the list");
}

/// A 160 px window: the Theme button may be gone (the door closes itself,
/// never stuck open with no list) or the list stays inside the screen.
#[test]
fn a_narrow_window_never_leaves_the_door_open_without_a_list_or_off_screen() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(160.0, 480.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    h.state_mut().state.ribbon_theme_open = true;
    h.run_steps(6);
    let list = h.query_by_role_and_label(Role::CheckBox, "Tritanopia").map(|n| n.rect());
    match list {
        Some(r) => assert!(r.right() <= 160.5 && r.left() >= -0.5, "the list left the screen: {r:?}"),
        None => assert!(!h.state().state.ribbon_theme_open, "a door whose button is gone closes itself"),
    }
}
