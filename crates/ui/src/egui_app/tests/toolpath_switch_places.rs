//! #9962: the switch of all toolpaths is drawn where the user looks: a row of the Display menu
//! of the bottom bar and a button of its default set, both the one command `Cmd::Paths`. It had
//! only the Browser's View drop-down and the command search since the ribbon became one row.
//! Gate map: covers ui::egui_app::display_menu, ui::egui_app::viewport_toolbar.
//! Provenance: our own tests over our own shell; no vendor material.

use egui::Vec2;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;
use crate::egui_app::display_menu as dm;
use crate::egui_app::viewport_bar::Nav;
use crate::egui_app::viewport_toolbar::{self as bar, DEFAULT};

/// The row and the button show the same state and run the same command.
#[test]
fn the_display_menu_row_and_the_bar_button_are_one_switch() {
    let mut h = shell_harness();
    h.run_steps(3);
    assert!(!h.state().state.show_all_paths, "the input state: off");
    open_view_menu(&mut h);
    let row = h.get_by_label(dm::TOOLPATHS);
    assert_eq!(row.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
    row.click();
    h.run_steps(3);
    assert!(h.state().state.show_all_paths, "the row turns it on");
    assert_eq!(h.get_by_label(dm::TOOLPATHS).accesskit_node().toggled(), Some(egui::accesskit::Toggled::True), "the row shows it");
    // The button of the bar: the same command.
    bar::press(&mut h.state_mut().state, Nav::Paths);
    h.run_steps(3);
    assert!(!h.state().state.show_all_paths, "the button turns it off");
    assert_eq!(h.get_by_label(dm::TOOLPATHS).accesskit_node().toggled(), Some(egui::accesskit::Toggled::False), "the row follows");
}

/// The three names and the place agree, and the search says the Display menu.
#[test]
fn the_three_names_and_the_place_of_the_switch_agree() {
    assert_eq!(crate::egui_app::viewport_bar::label(Nav::Paths), "Show or hide toolpaths");
    assert_eq!(dm::TOOLPATHS, "All toolpaths");
    for word in ["paths", "toolpaths", "show paths"] {
        let hits = panes::search_hits(&State::new(), word);
        assert!(hits.iter().any(|h| h.cmd == Cmd::Paths && h.path == "Display › Show › All toolpaths"), "{word:?} finds it and the place is the Display menu: {hits:?}");
    }
    // The hover of the button says on or off, and that it is every operation (the switch off
    // hides the selected one too: `hidden_paths`, as on main).
    for on in [false, true] {
        let mut state = State::new();
        state.show_all_paths = on;
        let tip = crate::egui_app::viewport_bar::tooltip(Nav::Paths, &state);
        assert!(tip.starts_with(if on { "All toolpaths: on" } else { "All toolpaths: off" }) && tip.contains("path of every operation"), "{tip}");
    }
}

/// The default bar has the button, after Frame; it is drawn at 1024 and at 1366 points wide,
/// with the Display button, inside the window.
#[test]
fn the_default_bar_draws_the_toolpaths_button_at_both_widths() {
    assert_eq!(DEFAULT.iter().position(|n| *n == Nav::Paths), DEFAULT.iter().position(|n| *n == Nav::Frame).map(|f| f + 1));
    for width in [1024.0_f32, 1366.0] {
        let mut h = Harness::builder().with_size(Vec2::new(width, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        let button = h.get_by_role_and_label(Role::Button, "Show or hide toolpaths").rect();
        let display = hud(h.state()).nav_rect(viewport_hud::Nav::Display);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, 768.0));
        assert!(window.contains_rect(button) && window.contains_rect(display), "{width}: {button:?} {display:?}");
        assert!(button.left() > display.left(), "{width}: after the Display button");
    }
}

/// The Display menu keeps its height: with the new rows every row is on screen at 1366 x 768,
/// on the full pill and on a compact one (a narrow window).
#[test]
fn the_display_menu_fits_the_window_with_the_new_rows() {
    for (width, compact) in [(1366.0_f32, false), (500.0, true)] {
        let mut h = Harness::builder().with_size(Vec2::new(width, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
        click_viewport(&mut h, p);
        let window = h.ctx.content_rect();
        for row in [dm::GROUP_SHOW, dm::GROUP_PROJECTION, dm::GROUP_MODE] {
            let at = h.query_all_by_label(row).map(|n| n.rect()).max_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap_or_else(|| panic!("{width}: the row {row}"));
            assert!(window.contains_rect(at), "{width} (compact {compact}): {row} is on screen: {at:?}");
        }
    }
}

/// A person whose stored list equals the OLD default (eight buttons) made a choice: it stays
/// as it is and does not get the new button. A person who never changed the bar gets it.
#[test]
fn an_old_stored_default_keeps_its_eight_buttons_and_no_choice_gets_the_new_one() {
    let old = [Nav::Front, Nav::Top, Nav::Right, Nav::Iso, Nav::Orbit, Nav::Pan, Nav::Zoom, Nav::Frame];
    let mut state = State::new();
    assert_eq!(bar::items(&state), DEFAULT.to_vec(), "no choice: the default, with the new button");
    state.viewport_toolbar = Some(old.iter().filter_map(|k| bar::id_of(*k)).map(str::to_owned).collect());
    assert_eq!(bar::items(&state), old.to_vec(), "a stored choice is kept as it is");
    // A list that is the new default is stored as no choice.
    bar::set(&mut state, &DEFAULT);
    assert!(state.viewport_toolbar.is_none());
}
