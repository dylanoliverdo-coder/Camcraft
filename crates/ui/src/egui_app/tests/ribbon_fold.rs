//! #5499: the ribbon's fold state is a view preference: it is written to
//! the per-user view file when Fold or Open is pressed, and the next run
//! starts the way this one ended.
//! Gate map: covers ui::state_view, ui::egui_app::panes::ribbon_search_ui, app::view.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use std::path::PathBuf;

use camcraft_app::view::{self, ViewPrefs, FILE_NAME};
use egui::accesskit::Role;

use super::panes;
use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-ribbon-fold-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    std::fs::canonicalize(&d).expect("canonical folder")
}

#[test]
fn the_fold_state_survives_a_restart() {
    let file = temp_dir("restart").join(FILE_NAME);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.view_store = Some(file.clone());
    h.run();
    assert!(!h.state().state.ribbon_view.folded, "the ribbon starts open");
    h.get_by_role_and_label(Role::Button, panes::FOLD_NAME).click();
    h.run_steps(4);
    assert!(h.state().state.ribbon_view.folded);
    // A new run reads the file and starts folded.
    let mut second = State::new();
    second.load_view_from(&file);
    assert!(second.ribbon_view.folded, "the next run starts folded");
    // Open writes the choice back; the run after that starts open.
    h.get_by_role_and_label(Role::Button, panes::OPEN_NAME).click();
    h.run_steps(4);
    let mut third = State::new();
    third.load_view_from(&file);
    assert!(!third.ribbon_view.folded, "the next run starts open again");
}

#[test]
fn an_older_view_file_starts_open_and_the_flag_round_trips() {
    let dir = temp_dir("old");
    let file = dir.join(FILE_NAME);
    std::fs::write(&file, format!(r#"{{"format":"{}","view":{{"show_gizmo_names":false}}}}"#, view::FORMAT))
        .expect("write an older file");
    let mut s = State::new();
    s.load_view_from(&file);
    assert!(!s.ribbon_view.folded, "a file without the key reads open");
    view::save(&file, &ViewPrefs { ribbon_folded: true, ..ViewPrefs::default() }).expect("save");
    let mut t = State::new();
    t.load_view_from(&file);
    assert!(t.ribbon_view.folded);
    t.set_ribbon_folded(false);
    assert!(!view::load(&file).0.ribbon_folded, "set_ribbon_folded writes at once");
}
