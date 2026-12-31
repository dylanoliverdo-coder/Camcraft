//! The entries of More under an open tool that write a file use the tool of
//! the document, so they wait for an edit that is not applied, with the reason
//! that Duplicate has. After Apply the file has the new number.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own tests over the AccessKit tree and our own library
//! file; no HSMWorks material involved.

use camcraft_app::my_tools as store;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::tool_library_assembly::{pick, window};
use super::super::tool_library_editor::{H, click_window_button, draft, library_window};
use super::super::*;
use super::TOOL;
use crate::egui_app::tool_library_dialog::frame::{APPLY, DUPLICATE};
use crate::egui_app::tool_library_dialog::item_actions::{COMPONENTS, EXPORT, MORE, REMOVE, SAVE_MINE};
use crate::egui_app::tool_library_dialog::convert;

const TYPED: f64 = 6.125;

/// The entries of the open More menu that are shut.
fn shut(h: &mut H) -> Vec<&'static str> {
    library_window(h).get_by_role_and_label(Role::ComboBox, MORE).click();
    h.run_steps(3);
    let off = [EXPORT, convert::OPEN, COMPONENTS, SAVE_MINE, REMOVE].into_iter()
        .filter(|l| h.get_by_role_and_label(Role::Button, l).accesskit_node().is_disabled()).collect();
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    off
}

fn with_folder(tag: &str) -> (H, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("camcraft-tool-more-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = window();
    h.state_mut().state.browser_build = true;
    h.state_mut().state.tool_list.mine.dir = Some(Some(dir.clone()));
    h.run_steps(2);
    let _ = crate::browser_files::take_offered();
    (h, dir)
}

/// The diameters of [`TOOL`] in the files that Export gave.
fn exported() -> Vec<f64> {
    crate::browser_files::take_offered().into_iter().filter_map(|(_, bytes, _)| {
        let text = String::from_utf8(bytes).ok()?;
        camcraft_app::tool_library::parse_tool_library(&text).ok()?.into_iter().find(|t| t.name == TOOL).map(|t| t.tool.diameter)
    }).collect()
}

fn mine(dir: &std::path::Path) -> Vec<f64> {
    store::load(&store::library_path(dir)).unwrap_or_default().into_iter().map(|t| t.tool.diameter).collect()
}

#[test]
fn export_and_save_to_my_tools_give_no_old_numbers() {
    let (mut h, dir) = with_folder("old");
    draft(&mut h).diameter = TYPED;
    h.run_steps(2);
    click_window_button(&mut h, EXPORT);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    click_window_button(&mut h, SAVE_MINE);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let (file, own) = (exported(), mine(&dir));
    println!("typed {TYPED}, not applied: exported {file:?}, My tools {own:?}, status {}", *h.state().state.status);
    assert_eq!((file, own), (vec![], vec![]), "no file gets the old number");
    assert_eq!(draft(&mut h).diameter, TYPED, "the typed number stays");
    click_window_button(&mut h, APPLY);
    click_window_button(&mut h, EXPORT);
    click_window_button(&mut h, SAVE_MINE);
    assert_eq!((exported(), mine(&dir)), (vec![TYPED], vec![TYPED]), "after Apply both have it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each entry of the menu, by the state of the editor: the two that write a
/// file wait as Duplicate does, for each kind of edit.
#[test]
fn the_entries_of_more_wait_as_duplicate_does() {
    let (mut h, dir) = with_folder("menu");
    let replaces = vec![convert::OPEN, COMPONENTS];
    let waits = vec![EXPORT, convert::OPEN, COMPONENTS, SAVE_MINE];
    let duplicate_off = |h: &H| library_window(h).get_by_role_and_label(Role::Button, DUPLICATE).accesskit_node().is_disabled();
    assert_eq!((shut(&mut h), duplicate_off(&h)), (replaces.clone(), false), "a clean editor");
    draft(&mut h).diameter = TYPED;
    h.run_steps(2);
    assert_eq!((shut(&mut h), duplicate_off(&h)), (waits.clone(), true), "typed numbers");
    click_window_button(&mut h, APPLY);
    assert_eq!((shut(&mut h), duplicate_off(&h)), (replaces.clone(), false), "after Apply");
    pick(&mut h, "BT30 ER20");
    assert_eq!((shut(&mut h), duplicate_off(&h)), (waits, true), "a picked holder");
    click_window_button(&mut h, crate::egui_app::tool_library_dialog::frame::REVERT);
    assert_eq!((shut(&mut h), duplicate_off(&h)), (replaces, false), "after Revert");
    let _ = std::fs::remove_dir_all(&dir);
}
