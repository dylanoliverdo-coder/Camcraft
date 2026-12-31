//! "Remove unused..." of the tool library, through the real shell: it names
//! the tools that the job does not use, asks, and removes them as one undo
//! step; a tool that is picked on the open operation page stays.
//! Gate map: covers ui::egui_app::tool_library_dialog::remove_unused and
//! app::tool_unused.
//! Provenance: our own tests over our own commands; no HSMWorks material
//! involved.

use egui::accesskit::Role;

use super::super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::tool_library_dialog::{item_actions, remove_unused};
use crate::state::CommandKind;

const USED: &str = "EM-0600-4FL";

fn window(names: &[&str]) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    for name in names {
        h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool {
            name: (*name).to_owned(),
            tool: camcraft_app::tools::catalog().into_iter().find(|(n, _)| n == name).map(|(_, t)| t).expect("in the catalog"),
        });
    }
    h.run_steps(4);
    h.state_mut().state.open_tool_library();
    h.state_mut().state.close_tool_in_library();
    h.run_steps(4);
    h
}

fn menu(h: &mut H) {
    library_window(h).get_by_role_and_label(Role::ComboBox, item_actions::MORE).click();
    h.run_steps(3);
}

fn tools(h: &H) -> Vec<String> {
    let mut v = h.state().state.tool_names();
    v.sort();
    v
}

#[test]
fn it_asks_removes_the_unused_tools_in_one_step_and_undo_brings_them_back() {
    let mut h = window(&["EM-0800-4FL", "EM-1000-4FL"]);
    let all = tools(&h);
    assert_eq!(all, [USED, "EM-0800-4FL", "EM-1000-4FL"]);
    menu(&mut h);
    h.get_by_role_and_label(Role::Button, remove_unused::OPEN).click();
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("EM-0800-4FL, EM-1000-4FL").next().is_some(), "the question names them");
    assert_eq!(tools(&h), all, "the question removes nothing");
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert_eq!(tools(&h), all);
    menu(&mut h);
    h.get_by_role_and_label(Role::Button, remove_unused::OPEN).click();
    h.run_steps(4);
    let done = h.state().state.history.done_len();
    h.get_by_role_and_label(Role::Button, &remove_unused::confirm(2)).click();
    h.run_steps(4);
    assert_eq!(tools(&h), [USED], "{}", h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), done + 1);
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(2);
    assert_eq!(tools(&h), all, "one undo brings both back");
}

#[test]
fn a_tool_picked_on_the_open_page_stays_and_without_one_the_entry_is_shut() {
    let mut h = window(&["EM-0800-4FL"]);
    assert_eq!(remove_unused::names(&h.state().state), ["EM-0800-4FL"]);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    h.state_mut().state.op_ui.tool = "EM-0800-4FL".to_owned();
    assert!(remove_unused::names(&h.state().state).is_empty(), "the page has it, not applied yet");
    menu(&mut h);
    let entry = h.get_by_role_and_label(Role::Button, remove_unused::OPEN);
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&entry).is_disabled());
}
