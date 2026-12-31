//! #5953: before/after evidence of the Issues card on the kit - the folded
//! pill and the open card with a refused generation, dark and light.
//! Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_5953_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the card.
//! Provenance: our own test, specced from the egui_kittest vendored
//! sources; no HSMWorks material involved.

use super::*;

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_5953_SHOTS_OUT"]
fn render_issues_evidence_5953() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_5953_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{theme}_pill.png"))).expect("save image");
        // A refused generation opens the card at its row.
        let (tx, rx) = std::sync::mpsc::channel();
        h.state_mut().state.gen_jobs.run_with("Contour1", rx);
        h.run_steps(1);
        let err = camcraft_app::commands::CommandError::Machining("Contour1: the tool does not reach the wall".into());
        assert!(tx.send(Err(err)).is_ok());
        h.run_steps(6);
        h.render().expect("render").save(out.join(format!("{theme}_card_failed.png"))).expect("save image");
        assert!(h.state_mut().dock.fold(&Tab::Issues));
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{theme}_pill_failed.png"))).expect("save image");
    }
}
