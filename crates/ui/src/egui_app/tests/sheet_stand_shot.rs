//! #9589: the window before and after the uncut-stock notice. Opt-in:
//! an ignored test that writes PNGs only when `CAMCRAFT_9589_SHOTS_OUT`
//! names a folder. The pin stays in `sheet_stand_tests`.
//! Gate map: evidence only; asserts the painted status, not a golden.
//! Provenance: our own status line, after `engrave_text_shots.rs`.

use super::structural::painted;
use super::*;

fn shows(h: &Harness<'static, ShellUi>, text: &str) -> bool {
    painted(h).iter().any(|(t, _)| t == text)
}

/// Before: the status is `ready`. After: the same window shows the sentence
/// `say_sheet_stands` writes. Run by hand for the PR pictures.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_9589_SHOTS_OUT"]
fn render_sheet_stand_status_9589() {
    let _lock = snapshot_guard();
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_9589_SHOTS_OUT").map(std::path::PathBuf::from)
    else {
        return;
    };
    let _ = std::fs::create_dir_all(&out);
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::seeded());
    *h.state_mut().state.status = "ready".to_owned();
    h.run_steps(2);
    assert!(
        shows(&h, "ready"),
        "the window paints ready before the notice"
    );
    h.render()
        .expect("render the window")
        .save(out.join("before-ready.png"))
        .expect("save the before picture");

    let err = "the device binds no storage buffers to a fragment shader";
    h.state_mut().state.stock_notice_browser = true;
    crate::egui_app::view_pass::say_sheet_stands(&mut h.state_mut().state, err);
    let sentence = h.state().state.sheet_stand.clone();
    assert!(sentence.contains("Use the desktop program to examine the cut stock."), "{sentence}");
    *h.state_mut().state.status = "regenerated 3 operation(s)".to_owned();
    h.state_mut().state.sim = Some(crate::state::Sim::new());
    h.run_steps(2);
    assert!(shows(&h, &sentence), "the window paints the notice: {sentence}");
    h.render()
        .expect("render the window")
        .save(out.join("after-sentence.png"))
        .expect("save the after picture");
}
