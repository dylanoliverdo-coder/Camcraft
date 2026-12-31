//! #5465: evidence of the WCS-origin-from-pivot rows, dark and light, on
//! the shipped first 4-axis part with its figure removed: the post
//! refused, the rows not stated, a stated figure, a refused input of each
//! kind, and the post that goes out once the figure is stated. Opt-in: an
//! ignored test that writes PNGs only when `CAMCRAFT_5465_SHOTS_OUT`
//! names a folder.
//! Gate map: evidence only; `setup_rotary_pivot.rs` holds the asserts.
//! Provenance: our own test, after `issues_shots.rs`; no vendor material.

use super::*;
use crate::egui_app::setup_rotary_pivot::{STATE_PIVOT, field_name};
use crate::state::SetupPage;
use egui::accesskit::Role;

type H = Harness<'static, ShellUi>;

fn shot(h: &mut H, out: &std::path::Path, name: &str) {
    // No hover tip over the rows: the pointer leaves the window.
    h.input_mut().events.push(Event::PointerGone);
    h.run_steps(4);
    h.render().expect("render").save(out.join(name)).expect("save image");
}

fn type_into(h: &mut H, axis: &str, text: &str) {
    let name = field_name(axis);
    h.get_by_role_and_label(Role::SpinButton, &name).scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::SpinButton, &name).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, &name).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run_steps(3);
}

fn post(h: &mut H, out: &std::path::Path) {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFile(out.to_path_buf()));
    h.run_steps(4);
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_5465_SHOTS_OUT"]
fn render_wcs_from_pivot_evidence_5465() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_5465_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("examples/first-4axis-part.camproj")).expect("the shipped example");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("the example parses");
    if let Some(s) = doc["entities"]
        .as_array_mut()
        .and_then(|es| es.iter_mut().find(|e| e["name"] == "Setup1"))
        .and_then(|e| e["setup"].as_object_mut())
    {
        s.remove("wcs_from_pivot");
    }
    let project = out.join("no-pivot.camproj.tmp");
    std::fs::write(&project, serde_json::to_string_pretty(&doc).expect("json")).expect("write the project");
    let nc = out.join("first-4axis-part.nc.tmp");
    for theme in ["dark", "light"] {
        let _ = std::fs::remove_file(&nc);
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1024.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.state_mut().state.pending.push_back(CommandKind::OpenProjectFile(project.clone()));
        h.run_steps(4);
        post(&mut h, &nc);
        shot(&mut h, &out, &format!("{theme}-1-post-refused.png"));
        crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
        h.run_steps(3);
        h.get_by_label(STATE_PIVOT).scroll_to_me();
        shot(&mut h, &out, &format!("{theme}-2-not-stated.png"));
        h.get_by_label(STATE_PIVOT).click();
        h.run_steps(3);
        type_into(&mut h, "Z", "0.375");
        h.get_by_label(STATE_PIVOT).scroll_to_me();
        shot(&mut h, &out, &format!("{theme}-3-stated.png"));
        type_into(&mut h, "X", "inf");
        shot(&mut h, &out, &format!("{theme}-4-refused-not-finite.png"));
        type_into(&mut h, "X", "5000");
        shot(&mut h, &out, &format!("{theme}-5-refused-too-large.png"));
        // G54 Y0 Z0 sit on the A centreline in this job: state that, and post.
        type_into(&mut h, "Z", "0");
        post(&mut h, &nc);
        h.get_by_label(STATE_PIVOT).scroll_to_me();
        shot(&mut h, &out, &format!("{theme}-6-posted.png"));
    }
    let _ = std::fs::remove_file(&project);
    let _ = std::fs::remove_file(&nc);
}
