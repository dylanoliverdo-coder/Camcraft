//! #5888: before/after evidence of the card fold - the shell at 1366 and
//! 1024 wide, dark and light, with every card open, the Browser folded
//! and both side cards folded. Opt-in: an ignored test that writes PNGs
//! only when `CAMCRAFT_5888_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the fold.
//! Provenance: our own test, specced from the egui_kittest vendored
//! sources; no HSMWorks material involved.

use super::*;
use crate::state::UiTarget;

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_5888_SHOTS_OUT"]
fn render_fold_evidence_5888() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_5888_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        for width in [1366.0_f32, 1024.0] {
            for (scene, tabs) in [("open", vec![]), ("browser_folded", vec![Tab::Browser]), ("both_folded", vec![Tab::Browser, Tab::Properties])] {
                let mut h = Harness::builder().with_size(Vec2::new(width, 768.0)).build_ui_state(frame, ShellUi::seeded());
                theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
                h.run_steps(3);
                crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
                h.run_steps(2);
                for tab in &tabs {
                    assert!(h.state_mut().dock.fold(tab), "{} folds", tab.title());
                }
                h.run_steps(6);
                let name = format!("{theme}_{}_{scene}.png", width as u32);
                h.render().expect("render").save(out.join(name)).expect("save image");
            }
        }
    }
}
