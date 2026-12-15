//! #5963: the kit's view compass in the shell - a tip click turns the camera and arms
//! nothing, Home reframes, a drag on the compass orbits and is absorbed.
//! Provenance: our own tests, from the kit's public `view_compass` API.

use super::*;
use solidcraft_ui_kit::view_compass;

/// Where the kit's compass draws the tip of `axis` over the laid-out pane.
fn tip_at(h: &mut Harness<'static, ShellUi>, axis: &str) -> egui::Pos2 {
    let sh = h.state();
    let hud = hud(sh);
    view_compass::tips(&viewport_hud::view_axes(&sh.state.cam), hud.centre())
        .into_iter()
        .find(|t| t.0 == axis)
        .map(|t| t.2)
        .expect("the compass draws all six axes")
}

/// The compass's core claim: clicking a tip turns the camera to that
/// standard view, with no queued command, and because the press is never
/// armed, the release picks nothing behind the compass.
#[test]
fn view_compass_tip_click_orients_and_arms_nothing() {
    let mut harness = shell_harness();
    harness.run();
    let status0 = harness.state().state.status.clone();
    let (target0, dist0) = (
        harness.state().state.cam.target,
        harness.state().state.cam.dist,
    );
    let p = tip_at(&mut harness, "z");
    click_viewport(&mut harness, p);
    {
        let sh = harness.state();
        assert!(
            (sh.state.cam.pitch - std::f64::consts::FRAC_PI_2).abs() < 1e-9,
            "the Z tip must stand the camera over the part, pitch {}",
            sh.state.cam.pitch
        );
        assert_eq!((sh.state.cam.target, sh.state.cam.dist), (target0, dist0));
        assert!(sh.left_press.is_none(), "the furniture must never arm a press");
        assert!(sh.state.drag.is_none());
        assert!(sh.state.pending.is_empty(), "orientation queues nothing");
        assert_eq!(sh.state.status, status0, "a compass click is not a pick");
    }
}

/// The compass's Home chip is the toolbar's Fit: the same reframe the F key runs.
#[test]
fn view_compass_home_reframes_the_document() {
    let mut harness = shell_harness();
    harness.run();
    harness.state_mut().state.cam.target = [400.0, 400.0, 400.0];
    harness.state_mut().state.cam.dist = 999.0;
    let centre = hud(harness.state()).centre();
    click_viewport(&mut harness, centre + egui::vec2(-37.0, -37.0));
    let sh = harness.state();
    assert!(sh.state.cam.dist < 999.0, "Home must reframe, dist {}", sh.state.cam.dist);
    assert!(sh.state.pending.is_empty(), "the queued command outlived the drain");
}

/// A press on the compass that is then dragged orbits the camera by the drag and must
/// not promote to a viewport gesture: the release behind the compass picks nothing.
#[test]
fn a_drag_started_on_the_compass_orbits_and_is_absorbed() {
    let mut harness = shell_harness();
    harness.run();
    let status0 = harness.state().state.status.clone();
    let p = hud(harness.state()).centre() + egui::vec2(0.0, 20.0);
    set_pos(&mut harness, p);
    button_at(&mut harness, egui::PointerButton::Primary, p, true);
    let yaw0 = harness.state().state.cam.yaw;
    let mut at = p;
    for _ in 0..4 {
        at += egui::vec2(8.0, 0.0);
        // The kit repaints each frame of an orbit, so the frame is stepped, not settled.
        harness.input_mut().events.push(Event::PointerMoved(at));
        harness.run_steps(1);
    }
    {
        let sh = harness.state();
        assert!(sh.state.drag.is_none(), "the compass must not promote a held press");
        assert_ne!(sh.state.cam.yaw, yaw0, "a drag on the compass orbits the view");
    }
    button_at(&mut harness, egui::PointerButton::Primary, at, false);
    harness.run_steps(2);
    let sh = harness.state();
    assert_eq!(sh.state.status, status0, "the release behind the compass must not pick");
    assert!(sh.state.pending.is_empty());
}
