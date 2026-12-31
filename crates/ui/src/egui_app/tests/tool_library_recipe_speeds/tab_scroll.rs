//! Flow v2 slice 36 (after #6137): the tool editor is one scroll of fold sections. A section that
//! the user opened stays open when another tool opens, and each value stands once in the editor.
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own structural test over the AccessKit tree; no HSMWorks material involved.

use super::super::tool_library_editor::{H, library_window, two_tools};
use super::super::*;
use super::open;
use crate::egui_app::tool_library_dialog::recipes_tab::TAB;
use crate::state::ToolSection;
use egui::accesskit::Role;

#[test]
fn an_open_section_stays_open_and_no_row_shows_twice() {
    let mut h = shell_harness();
    open(&mut h);
    let (name, other) = two_tools(&mut h);
    h.state_mut().state.open_tool_in_library(&name);
    h.run_steps(3);
    let is_open = |h: &H| h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).map(|e| e.face.is_open(ToolSection::Cutting));
    if is_open(&h) != Some(true) {
        library_window(&h).get_by_role_and_label(Role::DisclosureTriangle, TAB).click();
        h.run_steps(3);
    }
    assert_eq!(is_open(&h), Some(true));
    if let Some(e) = h.state_mut().state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
        e.face.set_open(ToolSection::Geometry, true);
    }
    h.run_steps(3);
    for label in ["Flutes", "Tool material"] {
        let n = library_window(&h).query_all_by_role_and_label(Role::ComboBox, label).count();
        assert_eq!(n, 1, "{label} is one field of the editor");
    }
    h.state_mut().state.open_tool_in_library(&other);
    h.run_steps(3);
    assert_eq!(is_open(&h), Some(true), "the next tool shows the same sections");
    library_window(&h).get_by_role_and_label(Role::DisclosureTriangle, TAB).scroll_to_me();
    h.run_steps(8);
    library_window(&h).get_by_role_and_label(Role::DisclosureTriangle, TAB).click();
    h.run_steps(3);
    assert_eq!(is_open(&h), Some(false), "a click folds it");
}
