//! The editor of the tool library over an open operation page with a number
//! that is typed and not committed: the number goes in one time, and each
//! command of the editor runs one time and does not wait for the page.
//! Gate map: covers ui::egui_app::fields_typed_first, ui::state_follow
//! (run_queue), ui::egui_app::tool_library_dialog.
//! Provenance: our own tests; no vendor material.

use super::super::tool_library_editor::{click_window_button, draft, tool};
use super::*;
use crate::egui_app::tool_library_dialog::frame::{APPLY, BACK};
use crate::state::CommandKind;

const TOOL: &str = "EM-0600-4FL";

/// The editor of [`TOOL`], opened by a door that does not press: the caret was
/// in a field of the page below.
fn over() -> H {
    let mut h = typed();
    h.state_mut().state.open_tool_in_library(TOOL);
    h.run_steps(6);
    assert!(h.state().state.tool_library.is_some(), "the window is open: {}", status(&h));
    h
}

#[track_caller]
fn idle(h: &H, what: &str) {
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "{what}: {} commands still wait", st.pending.len());
    assert_eq!(crate::egui_app::fields::typed_first::forget_held(&h.ctx), 0, "{what}: an event still waits");
}

#[test]
fn apply_and_rename_run_one_time_over_an_open_page() {
    let mut h = over();
    let before = steps(&h);
    draft(&mut h).diameter = 6.125;
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    h.run_steps(6);
    assert_eq!((tool(&h, TOOL).diameter, steps(&h)), (6.125, before + 1), "{}", status(&h));
    idle(&h, "Apply");
    let n = steps(&h);
    let faster = camcraft_app::tools::Tool { feed: 777.0, ..tool(&h, TOOL) };
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: TOOL.into(), tool: faster });
    h.run_steps(3);
    assert_eq!((tool(&h, TOOL).feed, steps(&h)), (777.0, n + 1), "{}", status(&h));
    idle(&h, "a command");
    let n = steps(&h);
    draft(&mut h).diameter = 6.25;
    h.run_steps(2);
    click_window_button(&mut h, BACK);
    h.run_steps(6);
    assert_eq!((tool(&h, TOOL).diameter, steps(&h)), (6.25, n + 1), "{}", status(&h));
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.open_tool().is_none()), "back on the list");
    idle(&h, "List");
    assert_eq!((h.state().state.op_ui.name.as_str(), pocket_stepover(&h.state().state.op_ui.params)), ("P1", 0.7), "the number of the page below");
}

/// The caret stays in the field of the page while commands come from outside.
#[test]
fn a_command_from_outside_does_not_hang_behind_the_window() {
    let mut h = typed();
    h.state_mut().state.open_tool_in_library(TOOL);
    let before = steps(&h);
    let faster = camcraft_app::tools::Tool { feed: 777.0, ..tool(&h, TOOL) };
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: TOOL.into(), tool: faster });
    h.run_steps(6);
    assert_eq!((tool(&h, TOOL).feed, steps(&h)), (777.0, before + 1), "{}", status(&h));
    idle(&h, "a command from outside");
    assert_eq!(pocket_stepover(&h.state().state.op_ui.params), 0.7, "the number of the page below");
}

/// A field of the editor with the caret, and Apply by a screen reader.
#[test]
fn a_typed_number_of_the_editor_is_in_its_apply() {
    let mut h = over();
    let before = steps(&h);
    super::super::tool_library_editor::library_window(&h).get_by_role_and_label(Role::SpinButton, "Diameter").focus();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("6.5".into()));
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    h.run_steps(6);
    assert_eq!((tool(&h, TOOL).diameter, steps(&h)), (6.5, before + 1), "{}", status(&h));
    idle(&h, "Apply with a typed number");
}
