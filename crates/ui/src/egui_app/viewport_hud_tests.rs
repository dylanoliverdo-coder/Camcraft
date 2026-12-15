//! The hud's laws against the kit's compass (#5963): the footprint holds the circle, a press
//! on the compass is consumed, the nav buttons keep their door, and each compass action lands
//! the camera where the toolbar's own press would.

use super::*;
use solidcraft_ui_kit::view_compass::ViewAction;

const SIX: [(&str, [f64; 3]); 6] = [
    ("x", [1.0, 0.0, 0.0]),
    ("-x", [-1.0, 0.0, 0.0]),
    ("y", [0.0, 1.0, 0.0]),
    ("-y", [0.0, -1.0, 0.0]),
    ("z", [0.0, 0.0, 1.0]),
    ("-z", [0.0, 0.0, -1.0]),
];

fn hud() -> Hud {
    Hud::new(egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(900.0, 640.0))).expect("room for the furniture")
}

fn eye(state: &State) -> [f64; 3] {
    view_axes(&state.cam).back
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
}

#[test]
fn the_footprint_holds_the_compass_circle() {
    let h = hud();
    assert!(h.compass.width() >= 2.0 * COMPASS_RADIUS && h.compass.height() >= 2.0 * COMPASS_RADIUS);
    assert!(h.on_compass(h.centre()));
    assert!(!h.on_compass(h.compass.min), "the footprint's corner is outside the circle");
}

#[test]
fn the_compass_is_inside_the_pane_and_clear_of_the_bar() {
    let h = hud();
    assert!(h.compass.max.x <= 900.0 && h.compass.min.y >= 0.0);
    assert!(!h.compass.intersects(h.bar));
}

#[test]
fn a_pane_too_narrow_for_the_furniture_has_no_hud() {
    let narrow = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(min_width() - 1.0, 640.0));
    assert!(Hud::new(narrow).is_none());
}

#[test]
fn the_hud_contains_the_compass_and_the_bar() {
    let h = hud();
    assert!(h.contains(h.centre()) && h.contains(h.bar.center()));
    assert!(!h.contains(egui::pos2(300.0, 300.0)));
}

#[test]
fn the_hand_cursor_is_for_the_nav_buttons_only() {
    let h = hud();
    assert!(!h.nav_contains(h.centre()), "the kit's compass sets its own cursor");
    assert!(h.nav_contains(h.nav_rect(Nav::Frame).center()));
}

#[test]
fn each_standard_view_has_one_toolbar_button() {
    for (_, d) in SIX {
        let kind = nav_of_dir(d).expect("an axis is a standard view");
        assert_eq!(viewport_toolbar::view_dir(kind), Some(d));
    }
    assert_eq!(nav_of_dir([0.577, 0.577, 0.577]), None);
}

#[test]
fn every_axis_tip_lands_the_eye_on_its_side() {
    for (axis, d) in SIX {
        let mut state = State::new();
        apply(&mut state, ViewAction::Snap { axis, direction: d });
        assert!(near(eye(&state), d), "{axis}: {:?}", eye(&state));
    }
}

#[test]
fn a_direction_that_is_no_standard_view_changes_nothing() {
    let mut state = State::new();
    let before = state.cam;
    apply(&mut state, ViewAction::Snap { axis: "x", direction: [0.7, 0.7, 0.0] });
    apply(&mut state, ViewAction::TurnAround);
    assert_eq!((state.cam.yaw, state.cam.pitch), (before.yaw, before.pitch));
}

#[test]
fn a_press_on_the_compass_is_consumed_and_changes_nothing() {
    let mut state = State::new();
    let h = hud();
    let before = (state.cam.yaw, state.cam.pitch);
    assert!(click(&mut state, &h, h.centre()));
    assert_eq!((state.cam.yaw, state.cam.pitch), before);
    assert!(state.pending.is_empty());
}

#[test]
fn a_press_outside_the_furniture_is_not_consumed() {
    let mut state = State::new();
    assert!(!click(&mut state, &hud(), egui::pos2(300.0, 300.0)));
}

#[test]
fn a_press_on_a_nav_button_runs_it() {
    let mut state = State::new();
    state.cam.yaw = 0.2;
    let h = hud();
    assert!(click(&mut state, &h, h.nav_rect(Nav::Iso).center()));
    assert_eq!((state.cam.yaw, state.cam.pitch), (-0.9, 0.5));
}

#[test]
fn the_tip_text_names_the_view_and_promises_no_shift_snap() {
    ensure_kit_host();
    let id = if SNAP_HINT { "ui.view_compass_tip_snap" } else { "ui.view_compass_tip" };
    let text = solidcraft_ui_text::format(id, &[("axis", "Z")]);
    assert_eq!(text, "View from Z. Click again to reverse. Drag to orbit.");
    assert!(!text.contains("Shift"), "a drag on the compass has no snap");
}

#[test]
fn the_view_menu_has_a_row_for_each_standard_view_and_frame() {
    use crate::egui_app::panes::{Cmd, Menu, TABLE};
    for kind in [Nav::Front, Nav::Back, Nav::Left, Nav::Right, Nav::Top, Nav::Bottom, Nav::Iso, Nav::Frame] {
        let cmd = viewport_toolbar::cmd_of(kind).expect("a view button has a command");
        assert!(
            TABLE.iter().any(|r| r.cmd == cmd && r.menu == Some(Menu::View)),
            "{kind:?} ({cmd:?}) has no View menu row, so the compass would be its only mouse route"
        );
        assert!(matches!(cmd, Cmd::Nav(_) | Cmd::Frame));
    }
}
