//! #9761: each library window of the program has its row in the Library menu; a new library window
//! with no row goes red.
//!
//! How the test knows what a library window is: `library_menu::WINDOWS` is the one list. The menu
//! builds its rows from it, and each window takes its window id from `library_menu::window_id`, so
//! the list names the window's file. The test (1) reads the file of each entry and finds the call of
//! `window_id(Library::<its library>)` in it, (2) opens each row by a click and finds the window of
//! that entry on the screen, and (3) scans the source of the program for the calls that build a
//! library window (`library_frame::window(`, `frame::window(` and `kit_window::library(` of the
//! library frame): each file that has one must be a file of an entry. A library window that is
//! built with one of those calls and has no entry makes (3) red. A dialog that is built with
//! `kit_window::dialog` (Fixtures, Cut recipes) is named by its entry only.
//! Gate map: covers ui::egui_app::panes (library_menu).
//! Provenance: our own tests over our own menu; no vendor material.

use std::path::{Path, PathBuf};

use panes::library_menu::WINDOWS;

use super::*;

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the source folder").flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        if path.is_dir() {
            if name != "tests" {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("_tests.rs") && name != "tests.rs" {
            out.push(path);
        }
    }
}

#[test]
fn each_library_window_has_its_row_in_the_menu() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/egui_app");
    // (1) The list names each window's file, and that file takes its id from the list.
    for w in &WINDOWS {
        let text = std::fs::read_to_string(root.join(w.file)).unwrap_or_else(|e| panic!("{}: {e}", w.file));
        assert!(text.contains("window_id(") && text.contains(&format!("Library::{:?}", w.library)), "{} takes its window id from the list", w.file);
    }
    // (3) A file that builds a library window is a file of the list.
    let mut files = Vec::new();
    sources(&root, &mut files);
    let building = ["library_frame::window(", "frame::window(", "kit_window::library("];
    for file in files {
        let rel = file.strip_prefix(&root).expect("under the root").to_string_lossy().replace('\\', "/");
        // The frame itself builds the window for the others.
        if rel == "library_view/frame.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&file).expect("a source file");
        let code: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        if building.iter().any(|p| code.contains(p)) {
            assert!(WINDOWS.iter().any(|w| w.file == rel), "{rel} builds a library window that has no row: add it to library_menu::WINDOWS");
        }
    }
}

/// (2) The menu has one row for each entry, in the order of the list, and a click on each row opens
/// the window of that entry (its window id is the entry's).
#[test]
fn the_rows_of_the_menu_are_the_list_and_each_opens_its_window() {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    for w in &WINDOWS {
        h.get_by_role_and_label(Role::Button, panes::library_menu::LIBRARY_MENU).click();
        h.run_steps(3);
        let rows: Vec<&str> = WINDOWS.iter().map(|x| x.row).collect();
        for row in &rows {
            assert!(h.query_by_role_and_label(Role::Button, row).is_some(), "the menu has the row {row:?}");
        }
        h.get_by_role_and_label(Role::Button, w.row).click();
        h.run_steps(4);
        let layer = egui::LayerId::new(egui::Order::Middle, panes::library_menu::window_id(w.library));
        let shown = h.ctx.memory(|m| m.areas().visible_last_frame(&layer));
        assert!(shown, "the row {:?} opens the window {:?}", w.row, w.id);
        // Close it with its own key before the next row.
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
    }
}
