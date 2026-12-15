//! Precision-touchpad viewport navigation pins.
//!
//! Gate map: covers ui::egui_app::shell, ui::egui_app::viewport_trackpad,
//! ui::viewport::camera.
//! Provenance: CamCraft's own UI gesture law over egui wheel events.

use super::structural::painted;
use super::*;

fn wheel(
    harness: &mut Harness<'static, ShellUi>,
    unit: egui::MouseWheelUnit,
    delta: egui::Vec2,
    modifiers: Modifiers,
) {
    harness.input_mut().events.push(Event::MouseWheel {
        unit,
        delta,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers,
    });
    harness.run_steps(2);
}

#[test]
fn precision_trackpad_scroll_pans_without_selection_or_history() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    h.input_mut().events.push(Event::PointerMoved(c));
    h.run();
    let before = (
        h.state().state.cam.target,
        h.state().state.cam.yaw,
        h.state().state.cam.pitch,
        h.state().state.cam.dist,
    );
    let selected = camcraft_app::model::selected_names(&h.state().state.world);
    h.state_mut().state.history.mark_clean();

    wheel(
        &mut h,
        egui::MouseWheelUnit::Point,
        egui::vec2(24.0, -16.0),
        Modifiers::NONE,
    );

    let state = &h.state().state;
    assert_ne!(state.cam.target, before.0, "point-scroll pans the camera");
    assert_eq!(state.cam.yaw, before.1);
    assert_eq!(state.cam.pitch, before.2);
    assert_eq!(state.cam.dist, before.3);
    assert!(state.trackpad_navigation);
    assert!(!state.history.is_dirty());
    assert!(state.pending.is_empty());
    assert_eq!(camcraft_app::model::selected_names(&state.world), selected);
    assert!(
        painted(&h)
            .iter()
            .any(|(text, _)| text == crate::egui_app::viewport_layout::TRACKPAD_LEGEND),
        "point-scroll shows the precision-trackpad controls"
    );

    h.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::Vec2::ZERO,
        phase: egui::TouchPhase::End,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
    assert!(
        !h.state().state.trackpad_navigation,
        "the mouse hint returns when the trackpad gesture ends"
    );
    assert!(
        painted(&h)
            .iter()
            .any(|(text, _)| text == crate::egui_app::viewport_layout::LEGEND),
        "the mouse controls return after trackpad movement stops"
    );
}

#[test]
fn precision_trackpad_pinch_zoom_is_cursor_centred() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    h.input_mut().events.push(Event::PointerMoved(c));
    h.run();
    let (distance, target, yaw, pitch) = {
        let cam = &h.state().state.cam;
        (cam.dist, cam.target, cam.yaw, cam.pitch)
    };
    h.state_mut().state.history.mark_clean();

    wheel(
        &mut h,
        egui::MouseWheelUnit::Point,
        egui::vec2(0.0, 12.0),
        Modifiers::COMMAND,
    );

    let state = &h.state().state;
    assert!(
        state.cam.dist < distance,
        "pinch spreading zooms in: {} vs {}",
        state.cam.dist,
        distance
    );
    assert_eq!(state.cam.yaw, yaw);
    assert_eq!(state.cam.pitch, pitch);
    for (got, want) in state.cam.target.iter().zip(target) {
        assert!(
            (got - want).abs() < 1e-6,
            "viewport-centred pinch holds the focal point"
        );
    }
    assert!(state.trackpad_navigation);
    assert!(!state.history.is_dirty());
    assert!(state.pending.is_empty());
}

#[test]
fn a_line_mouse_wheel_stays_in_mouse_zoom_mode() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    h.input_mut().events.push(Event::PointerMoved(c));
    h.run();
    let distance = h.state().state.cam.dist;

    wheel(
        &mut h,
        egui::MouseWheelUnit::Line,
        egui::vec2(0.0, 1.0),
        Modifiers::NONE,
    );

    let state = &h.state().state;
    assert!(
        state.cam.dist < distance,
        "a mouse wheel notch still zooms in"
    );
    assert!(
        !state.trackpad_navigation,
        "line wheel input stays in mouse mode"
    );
    assert!(
        painted(&h)
            .iter()
            .any(|(text, _)| text == crate::egui_app::viewport_layout::LEGEND),
        "the mouse wheel keeps the mouse legend"
    );
}
