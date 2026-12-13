//! #6137: each tool editor tab keeps its own scroll offset. The Tool tab is scrolled down; the
//! Recipes tab, opened after it, starts at its top and does not inherit that offset.
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own structural test over the AccessKit tree; no HSMWorks material involved.

use super::super::tool_library_editor::{H, click_window_button, library_window};
use super::super::*;
use super::open;
use crate::egui_app::tool_library_dialog::recipes_tab::TAB;
use egui::accesskit::Role;

#[test]
fn the_recipes_tab_does_not_inherit_the_scroll_offset_of_the_tool_tab() {
    let mut h = shell_harness();
    open(&mut h);
    click_window_button(&mut h, "Tool");
    h.run_steps(3);
    let type_y = |h: &H| library_window(h).get_by_role_and_label(Role::ComboBox, "Type").rect().min.y;
    let top = type_y(&h);
    let lowest = library_window(&h)
        .get_all_by_role(Role::SpinButton)
        .max_by(|a, b| a.rect().center().y.total_cmp(&b.rect().center().y));
    let Some(lowest) = lowest else { panic!("the Tool tab has a number field") };
    lowest.scroll_to_me();
    h.run_steps(4);
    assert!(type_y(&h) < top, "the Tool tab scrolled down");
    click_window_button(&mut h, TAB);
    h.run_steps(4);
    let tab_bottom = library_window(&h).get_by_role_and_label(Role::Button, TAB).rect().max.y;
    let first = library_window(&h).get_by_role_and_label(Role::Button, "Hold feed").rect().min.y;
    assert!(first > tab_bottom, "the Recipes tab starts at its top: its first row is at {first}, the tab row ends at {tab_bottom}");
}
