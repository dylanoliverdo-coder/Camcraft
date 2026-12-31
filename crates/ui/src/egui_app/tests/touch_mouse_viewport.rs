//! Direct touch keeps its own gesture law when a mouse nav tool is latched.
//!
//! Gate map: covers ui::egui_app::shell, ui::egui_app::viewport_touch,
//! ui::viewport::camera.
//! Provenance: CamCraft's own viewport input law over egui touch events.

use super::*;

const DEVICE: egui::TouchDeviceId = egui::TouchDeviceId(8);

fn start_touch(h: &mut Harness<'static, ShellUi>, at: egui::Pos2) {
    h.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Start,
            pos: at,
            force: None,
        },
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]);
    h.run();
}

fn move_touch(h: &mut Harness<'static, ShellUi>, at: egui::Pos2) {
    h.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Move,
            pos: at,
            force: None,
        },
        Event::PointerMoved(at),
    ]);
    h.run();
}

fn end_touch(h: &mut Harness<'static, ShellUi>, at: egui::Pos2) {
    h.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::End,
            pos: at,
            force: None,
        },
        Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        Event::PointerGone,
    ]);
    h.run_steps(3);
}

#[test]
fn one_finger_tap_picks_with_a_mouse_zoom_tool_latched() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    h.state_mut().state.nav_tool = Some(DragMode::Zoom);
    start_touch(&mut h, c);
    end_touch(&mut h, c);

    let state = &h.state().state;
    assert_eq!(
        state.status, "selected Block",
        "touch tap still picks the block"
    );
    assert_eq!(
        state.nav_tool,
        Some(DragMode::Zoom),
        "touch keeps the mouse tool latched"
    );
    assert!(state.pending.is_empty());
}

#[test]
fn a_batched_touch_tap_still_picks_with_a_mouse_tool_latched() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    h.state_mut().state.nav_tool = Some(DragMode::Zoom);
    h.input_mut().events.extend([
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Start,
            pos: c,
            force: None,
        },
        Event::PointerMoved(c),
        Event::PointerButton {
            pos: c,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::Touch {
            device_id: DEVICE,
            id: egui::TouchId(1),
            phase: egui::TouchPhase::End,
            pos: c,
            force: None,
        },
        Event::PointerButton {
            pos: c,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        Event::PointerGone,
    ]);
    h.run_steps(3);

    assert_eq!(
        h.state().state.status,
        "selected Block",
        "raw touch events own a same-frame tap"
    );
    assert_eq!(h.state().state.nav_tool, Some(DragMode::Zoom));
}

#[test]
fn one_finger_drag_orbits_then_the_mouse_keeps_its_latched_tool() {
    for mouse_tool in [DragMode::Pan, DragMode::Zoom] {
        let mut h = shell_harness();
        let c = vp_center(h.state());
        h.state_mut().state.nav_tool = Some(mouse_tool);
        h.state_mut().state.history.mark_clean();
        let (target, yaw, pitch, dist) = {
            let cam = &h.state().state.cam;
            (cam.target, cam.yaw, cam.pitch, cam.dist)
        };

        start_touch(&mut h, c);
        let moved = c + egui::vec2(28.0, 10.0);
        move_touch(&mut h, moved);
        {
            let state = &h.state().state;
            assert_eq!(
                state.drag,
                Some(DragMode::Orbit),
                "touch ignores the {mouse_tool:?} mouse tool"
            );
            assert_eq!(state.cam.target, target, "one-finger touch does not pan");
            assert_eq!(state.cam.dist, dist, "one-finger touch does not zoom");
            assert_ne!(state.cam.yaw, yaw, "one-finger touch turns yaw");
            assert_ne!(state.cam.pitch, pitch, "one-finger touch turns pitch");
            assert_eq!(state.nav_tool, Some(mouse_tool));
        }
        end_touch(&mut h, moved);

        let (mouse_target, mouse_dist) = {
            let cam = &h.state().state.cam;
            (cam.target, cam.dist)
        };
        set_pos(&mut h, c);
        button_at(&mut h, egui::PointerButton::Primary, c, true);
        let mouse_moved = c + egui::vec2(0.0, 50.0);
        set_pos(&mut h, mouse_moved);
        assert_eq!(
            h.state().state.drag,
            Some(mouse_tool),
            "the mouse tool returns after touch"
        );
        match mouse_tool {
            DragMode::Pan => {
                assert_ne!(
                    h.state().state.cam.target,
                    mouse_target,
                    "physical mouse pans"
                );
            }
            DragMode::Zoom => {
                assert_ne!(h.state().state.cam.dist, mouse_dist, "physical mouse zooms");
            }
            DragMode::Orbit => {}
        }
        button_at(&mut h, egui::PointerButton::Primary, mouse_moved, false);
        assert!(h.state().state.pending.is_empty());
        assert!(!h.state().state.history.is_dirty());
    }
}
