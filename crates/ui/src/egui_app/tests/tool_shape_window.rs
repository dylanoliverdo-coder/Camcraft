//! #2397, flow v2 slice 36b: the tool shape editor window and the new-tool
//! flow in the tool library's editor. When Add tool lands, the editor shows
//! the saved tool with its normal controls - the Edit tool shape button -
//! without a second selection.
//! Provenance: our own structural tests over the shipping tool page.
//! Gate map: covers ui::egui_app::tool_settings, ui::actions.

use super::tool_library_editor::{draft, library_window};
use super::*;
use egui_kittest::kittest::NodeT;

/// Drive the new-tool door of the Tool library: New tool… opens the editor on
/// a numbered draft. No selection is used after the add.
fn begin_new_tool_from_the_library_door(h: &mut Harness<'static, ShellUi>) {
    h.get_by_label("Library menu").click();
    h.run_steps(2);
    h.get_by_label("Tools…").click();
    h.run_steps(3);
    super::tool_library_editor::click_window_button(h, "New tool…");
    h.run_steps(3);
    assert!(h.state().state.library_draft_is_new(), "the door opens the numbered draft");
}

/// #2397 review: after New tool… → Add tool, the editor must leave the draft
/// and show the saved tool's normal controls, including Edit tool shape,
/// without another selection.
#[test]
fn add_tool_selects_the_saved_tool_and_opens_its_shape() {
    let mut h = shell_harness();
    begin_new_tool_from_the_library_door(&mut h);
    let name = draft(&mut h).name.clone();
    assert!(!name.is_empty(), "the draft is numbered already");
    h.get_by_label("Add tool").click_accesskit();
    h.run_steps(3);

    // The editor shows the saved tool, and the draft is over: no second
    // selection was made.
    assert!(!h.state().state.library_draft_is_new(), "the draft ends with the add");
    assert_eq!(h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()), Some(name.as_str()));
    assert!(
        model::find_by_name(&h.state().state.world, &name).is_some(),
        "the tool landed in the document"
    );

    // The normal controls show: the shape door.
    library_window(&h).get_by_label("Edit tool shape").click_accesskit();
    h.run_steps(3);
    assert_eq!(h.state().state.tool_shape_editor.as_deref(), Some(name.as_str()));
    let titled = format!("Tool shape: {name}");
    assert!(
        h.query_all_by_role(egui::accesskit::Role::Window)
            .any(|n| n.accesskit_node().label().as_deref() == Some(titled.as_str())),
        "the shape window opens on the tool added without a browser selection"
    );
}

/// #2875 review: a draft name that matches a saved tool must not turn the
/// draft into that tool: Add tool is shut with the reason, the typed numbers
/// stay, and the saved tool does not change.
#[test]
fn a_new_tool_with_a_taken_name_stays_a_draft() {
    let mut h = shell_harness();
    begin_new_tool_from_the_library_door(&mut h);
    let saved = super::tool_library_editor::tool(&h, "EM-0600-4FL");
    let done = h.state().state.history.done_len();
    draft(&mut h).diameter = 7.25;
    draft(&mut h).name = "EM-0600-4FL".into();
    h.run_steps(3);
    assert!(h.state().state.library_draft_is_new() && !draft(&mut h).exists);
    assert!((draft(&mut h).diameter - 7.25).abs() < 1e-12, "the typed diameter stays");
    let win = library_window(&h);
    assert!(win.get_by_role_and_label(egui::accesskit::Role::Button, "Add tool").accesskit_node().is_disabled());
    assert!(win.query_by_label("That name is already in the document.").is_some(), "the reason stands beside it");
    assert!(win.query_by_label("Edit tool shape").is_none(), "a draft has no shape window");
    // Another way out than Cancel does not drop the typed draft silently.
    assert!(win.query_by_role_and_label(egui::accesskit::Role::Tab, "Library").is_none(), "the pages come back with the list");
    crate::egui_app::tool_library_dialog::leave::open_tool(&mut h.state_mut().state, "EM-0800-4FL");
    h.run_steps(3);
    assert!(h.state().state.library_draft_is_new(), "the draft stays");
    assert!(h.state().state.error_for(crate::state::ErrorScope::Tool).is_some_and(|m| m.contains("Add tool or Cancel")));
    super::tool_library_editor::click_window_button(&mut h, "Cancel");
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.editor.is_none()), "Cancel drops the draft");
    assert_eq!(h.state().state.history.done_len(), done, "nothing landed");
    assert_eq!(super::tool_library_editor::tool(&h, "EM-0600-4FL"), saved);
}

#[test]
fn close_tool_shape_editor_keeps_the_tool() {
    let mut harness = shell_harness();
    harness.state_mut().state.pending.push_back(CommandKind::Select(None));
    harness.state_mut().state.ui_target = UiTarget::None;
    crate::actions::open_tool_shape_editor(&mut harness.state_mut().state, "EM-0600-4FL");
    harness.run_steps(2);
    assert!(harness.state().state.tool_shape_editor.is_some());
    // A library holder pick is a shape draft: it goes with the window.
    harness.state_mut().state.pick_library_holder("BT30 ER20");
    assert!(harness.state().state.tool_profile_ui.library.is_some());
    // The status toast has a Close of its own; this test clicks the window's.
    harness.state_mut().state.status.clear();
    harness.run_steps(2);
    harness.get_by_label("Close").click();
    harness.run_steps(2);
    let state = &harness.state().state;
    assert!(state.tool_shape_editor.is_none());
    assert!(state.tool_profile_ui.library.is_none(), "the shape draft goes with the window");
    assert!(model::find_by_name(&state.world, "EM-0600-4FL").is_some());
    crate::actions::open_tool_shape_editor(&mut harness.state_mut().state, "EM-0600-4FL");
    harness.run_steps(2);
    assert!(
        harness.state().state.tool_profile_ui.library.is_none(),
        "reopening starts a fresh shape draft"
    );
}

/// #6300 slice D: a refusal in the tool shape window is a word above the
/// shape; the reason is a row of the Issues card and is on no page.
#[test]
fn a_refusal_in_the_tool_shape_window_is_a_word_and_a_row_of_the_card() {
    use crate::egui_app::issues_card::rows::{self, Fix};
    use crate::state::ErrorScope;
    const WHY: &str = "tool not updated: boom-6300";
    let mut h = shell_harness();
    begin_new_tool_from_the_library_door(&mut h);
    h.get_by_label("Add tool").click_accesskit();
    h.run_steps(3);
    library_window(&h).get_by_label("Edit tool shape").click_accesskit();
    h.run_steps(3);
    assert!(h.state().state.tool_shape_editor.is_some(), "the shape window is open");
    h.state_mut().state.refuse(ErrorScope::Tool, WHY.into());
    // The status line of a Tool refusal is the area of an other slice.
    *h.state_mut().state.status = String::new();
    h.run_steps(2);
    assert!(h.query_all_by_label("Refused - see Issues").count() >= 1, "the window says the word");
    assert!(h.query_by_label_contains("boom-6300").is_none(), "the reason is on no page");
    let row = rows::collect(&h.state().state).into_iter().find(|r| r.fix == Fix::ToolLibrary("refusal".into()));
    assert!(row.is_some_and(|r| r.cause.contains("boom-6300")), "the reason is a row of the card");
}
