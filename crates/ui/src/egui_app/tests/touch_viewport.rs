//! Local prototype pins for direct touchscreen viewport navigation.
//!
//! Gate map: covers ui::egui_app::shell, ui::egui_app::viewport_touch,
//! ui::egui_app::viewport_trackpad, ui::viewport::camera.
//! Provenance: CamCraft's own UI gesture law over egui touch events.

use super::structural::painted;
use super::*;

const DEVICE: egui::TouchDeviceId = egui::TouchDeviceId(7);

fn touch(
    harness: &mut Harness<'static, ShellUi>,
    id: u64,
    phase: egui::TouchPhase,
    pos: egui::Pos2,
) {
    harness.input_mut().events.push(Event::Touch {
        device_id: DEVICE,
        id: egui::TouchId(id),
        phase,
        pos,
        force: None,
    });
    harness.run();
}

fn start_pair(harness: &mut Harness<'static, ShellUi>, first: egui::Pos2, second: egui::Pos2) {
    harness.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Start,
            pos: first,
            force: None,
        },
        Event::PointerMoved(first),
        Event::PointerButton {
            pos: first,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]);
    harness.run();
    touch(harness, 2, egui::TouchPhase::Start, second);
}

fn move_pair(harness: &mut Harness<'static, ShellUi>, first: egui::Pos2, second: egui::Pos2) {
    harness.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Move,
            pos: first,
            force: None,
        },
        Event::PointerMoved(first),
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(2),
            phase: egui::TouchPhase::Move,
            pos: second,
            force: None,
        },
    ]);
    harness.run();
}

fn end_pair(harness: &mut Harness<'static, ShellUi>, first: egui::Pos2, second: egui::Pos2) {
    touch(harness, 2, egui::TouchPhase::End, second);
    harness.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::End,
            pos: first,
            force: None,
        },
        Event::PointerButton {
            pos: first,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        Event::PointerGone,
    ]);
    harness.run();
    harness.run_steps(2);
}

#[test]
fn two_fingers_pan_without_orbit_or_selection() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    let before = (
        h.state().state.cam.target,
        h.state().state.cam.yaw,
        h.state().state.cam.pitch,
        h.state().state.cam.dist,
    );
    let selected = camcraft_app::model::selected_names(&h.state().state.world);
    h.state_mut().state.history.mark_clean();

    start_pair(
        &mut h,
        c + egui::vec2(-30.0, 0.0),
        c + egui::vec2(30.0, 0.0),
    );
    move_pair(
        &mut h,
        c + egui::vec2(-5.0, 20.0),
        c + egui::vec2(55.0, 20.0),
    );
    let state = &h.state().state;
    assert_ne!(state.cam.target, before.0, "the pair pans the target");
    assert_eq!(state.cam.yaw, before.1, "pan does not orbit");
    assert_eq!(state.cam.pitch, before.2, "pan does not orbit");
    assert_eq!(state.cam.dist, before.3, "pure translation does not zoom");
    assert!(
        state.drag.is_none(),
        "the emulated first-finger pointer is not a drag"
    );

    end_pair(
        &mut h,
        c + egui::vec2(-5.0, 20.0),
        c + egui::vec2(55.0, 20.0),
    );
    assert!(
        h.state().state.pending.is_empty(),
        "touch navigation never queues a pick"
    );
    assert!(
        !h.state().state.history.is_dirty(),
        "touch navigation never reaches history"
    );
    assert_eq!(
        camcraft_app::model::selected_names(&h.state().state.world),
        selected
    );
}

#[test]
fn pinch_zooms_about_its_midpoint() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    let (distance, target, yaw, pitch) = {
        let cam = &h.state().state.cam;
        (cam.dist, cam.target, cam.yaw, cam.pitch)
    };

    start_pair(
        &mut h,
        c + egui::vec2(-35.0, 0.0),
        c + egui::vec2(35.0, 0.0),
    );
    move_pair(
        &mut h,
        c + egui::vec2(-70.0, 0.0),
        c + egui::vec2(70.0, 0.0),
    );
    let cam = &h.state().state.cam;
    assert!(
        (cam.dist - distance * 0.5).abs() < 1e-6,
        "pinch spread doubles magnification: {} vs {}",
        cam.dist,
        distance
    );
    assert_eq!(cam.yaw, yaw);
    assert_eq!(cam.pitch, pitch);
    for (got, want) in cam.target.iter().zip(target) {
        assert!(
            (got - want).abs() < 1e-6,
            "viewport-centred pinch holds the focal point"
        );
    }
}

#[test]
fn a_touch_screen_gets_the_touch_gesture_hint() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    h.run();
    touch(&mut h, 1, egui::TouchPhase::Start, c);
    let texts = painted(&h);
    assert!(
        texts
            .iter()
            .any(|(text, _)| text == crate::egui_app::viewport_layout::TOUCH_LEGEND),
        "the viewport names the direct-touch controls"
    );
    touch(&mut h, 1, egui::TouchPhase::End, c);
    let texts = painted(&h);
    assert!(
        texts
            .iter()
            .any(|(text, _)| text == crate::egui_app::viewport_layout::LEGEND),
        "the mouse controls return when every finger lifts"
    );
}

#[test]
fn touchscreen_ownership_suppresses_synthesized_trackpad_scroll() {
    let mut expected = shell_harness();
    let c = vp_center(expected.state());
    start_pair(
        &mut expected,
        c + egui::vec2(-30.0, 0.0),
        c + egui::vec2(30.0, 0.0),
    );
    move_pair(
        &mut expected,
        c + egui::vec2(-5.0, 20.0),
        c + egui::vec2(55.0, 20.0),
    );
    let want = (expected.state().state.cam.target, expected.state().state.cam.dist);

    let mut actual = shell_harness();
    let c = vp_center(actual.state());
    start_pair(
        &mut actual,
        c + egui::vec2(-30.0, 0.0),
        c + egui::vec2(30.0, 0.0),
    );
    actual.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Move,
            pos: c + egui::vec2(-5.0, 20.0),
            force: None,
        },
        Event::PointerMoved(c + egui::vec2(-5.0, 20.0)),
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(2),
            phase: egui::TouchPhase::Move,
            pos: c + egui::vec2(55.0, 20.0),
            force: None,
        },
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(120.0, -80.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        },
    ]);
    actual.run();

    assert_eq!(
        actual.state().state.cam.target,
        want.0,
        "a simultaneous wheel event cannot add a second pan"
    );
    assert_eq!(
        actual.state().state.cam.dist,
        want.1,
        "a simultaneous wheel event cannot add a second zoom"
    );
    assert!(!actual.state().state.trackpad_navigation);
}

#[test]
fn lifting_one_finger_keeps_the_last_finger_from_orbiting_or_picking() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    let (yaw, pitch) = {
        let cam = &h.state().state.cam;
        (cam.yaw, cam.pitch)
    };
    h.state_mut().state.history.mark_clean();
    start_pair(
        &mut h,
        c + egui::vec2(-30.0, 0.0),
        c + egui::vec2(30.0, 0.0),
    );
    move_pair(
        &mut h,
        c + egui::vec2(-5.0, 10.0),
        c + egui::vec2(55.0, 10.0),
    );
    let target = h.state().state.cam.target;

    touch(&mut h, 2, egui::TouchPhase::End, c + egui::vec2(55.0, 10.0));
    h.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Move,
            pos: c + egui::vec2(35.0, 35.0),
            force: None,
        },
        Event::PointerMoved(c + egui::vec2(35.0, 35.0)),
    ]);
    h.run();

    assert_eq!(h.state().state.cam.target, target);
    assert_eq!(h.state().state.cam.yaw, yaw);
    assert_eq!(h.state().state.cam.pitch, pitch);
    assert!(h.state().state.drag.is_none());

    h.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::End,
            pos: c + egui::vec2(35.0, 35.0),
            force: None,
        },
        Event::PointerButton {
            pos: c + egui::vec2(35.0, 35.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        Event::PointerGone,
    ]);
    h.run_steps(3);
    assert!(h.state().state.pending.is_empty());
    assert!(!h.state().state.history.is_dirty());
}
