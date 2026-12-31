//! #1119: the tool library window names each input - the cutting tool
//! page with a three-part component stack built, and the Holders page -
//! through the name census (the dock splitters are listed only).
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own accessibility law over the AccessKit tree.
//! Structural only: no golden PNG.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::name_census::census;
use super::tool_library_components::{A, lib_dir, shell, shop};
use super::tool_library_editor::{library_window, open_in_window};
use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, stack};

#[test]
fn the_tool_library_names_every_input_with_a_stack_and_on_the_holders_page() {
    let dir = lib_dir("names-sweep");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in_window(&mut h, A);
    for text in ["BT40 CYL 20", "fly-25 in BT40 CYL 20 CSW", "CCMT09T304 in fly-25 CSW1"] {
        library_window(&h).get_by_role_and_label(Role::ComboBox, stack::ADD).scroll_to_me();
        h.run_steps(4);
        library_window(&h).get_by_role_and_label(Role::ComboBox, stack::ADD).click();
        h.run_steps(2);
        h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(text)).click();
        h.run_steps(3);
    }
    census(&h, "tool library: tool with a stack");
    super::tool_library_editor::click_window_button(&mut h, HOLDERS_PAGE);
    census(&h, "tool library: holders");
}
