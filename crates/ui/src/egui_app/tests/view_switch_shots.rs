//! #9962: evidence pictures of the view switches: the window (Browser header and bottom bar),
//! and the Display menu with its Machine flyout open, with a machine mounted and without one.
//! Opt-in: an ignored test that writes PNGs only when `CAMCRAFT_9962_SHOTS_OUT` names a folder;
//! `CAMCRAFT_9962_TAG` names the set (before, after). It asserts nothing.
//! Gate map: evidence only.
//! Provenance: our own test, specced from the egui_kittest vendored sources; no HSMWorks material.

use super::*;

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_9962_SHOTS_OUT"]
fn render_view_switch_evidence_9962() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_9962_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_9962_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        for (scene, machine) in [("window", false), ("menu_no_machine", false), ("menu_machine", true)] {
            let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
            theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
            h.run_steps(4);
            if machine {
                super::machine_view::mount(&h.state().state, super::machine_view::MILL);
                h.run_steps(3);
            }
            if scene != "window" {
                let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
                click_viewport(&mut h, p);
                let flyout = h.query_all_by_label("Show").map(|n| n.rect()).max_by(|a, b| a.min.y.total_cmp(&b.min.y));
                if let Some(at) = flyout {
                    click_viewport(&mut h, at.center());
                }
            }
            h.run_steps(3);
            h.render().expect("render").save(out.join(format!("{tag}-{theme}-{scene}.png"))).expect("save image");
        }
    }
}
