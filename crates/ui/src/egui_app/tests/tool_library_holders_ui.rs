//! #3897 (U6 of #3663): the Holders page of the tool library window. The
//! list groups the built-in holders by taper with the count of the tools
//! that use each one; a holder opens in a read-only view that lists those
//! tools (a click opens the tool in the editor) and draws the outline,
//! built only when its input changes. No click here queues a command.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::accesskit::Role;

use super::tool_library_editor::{H, click_window_button, library_window};
use super::tool_library_mockup::{HOLDER, seeded_in_holder};
use super::*;
use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, holder_shelf, holder_view, holders, item_actions};
use crate::state::LibraryPage;

#[path = "tool_library_holder_kinds.rs"]
mod tool_library_holder_kinds;

/// Open the window on its Holders page.
pub(super) fn open_holders(h: &mut H) {
    crate::egui_app::tests::view_menu::open_tools(h);
    h.run_steps(2);
    click_window_button(h, HOLDERS_PAGE);
}

/// Select the holder of the document `name` and open it in the holder form.
pub(super) fn edit_holder(h: &mut H, name: &str) {
    click_window_button(h, name);
    click_window_button(h, item_actions::EDIT);
}

/// Narrow the holder rows to `HOLDER`, so its row is in view (a long
/// list scrolls, and a click lands where the row is drawn).
pub(super) fn filter_to_holder(h: &mut H) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.holders.filter = HOLDER.to_owned();
    }
    h.run_steps(3);
}

fn has(h: &H, label: &str) -> bool {
    library_window(h).query_all_by_label(label).next().is_some()
}

#[test]
fn a_holder_lists_the_tools_that_use_it() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    open_holders(&mut h);
    let done = h.state().state.history.done_len();
    filter_to_holder(&mut h);
    assert!(has(&h, "1 tool"), "the list counts the one tool in {HOLDER}");
    click_window_button(&mut h, HOLDER);
    let view = h.state().state.tool_library.as_ref().map(|v| v.holders.open.clone());
    assert_eq!(view, Some(Some(HOLDER.to_owned())), "the holder is selected");
    assert!(has(&h, holder_view::SHIPPED), "the card says that it is read-only");
    assert!(has(&h, &name), "the card lists {name}");
    assert!(has(&h, "ER32 collet"), "the card shows the clamp");
    // A click on the tool opens it in the editor, on the tool list.
    click_window_button(&mut h, &format!("Edit {name}"));
    let st = &h.state().state;
    let v = st.tool_library.as_ref().unwrap_or_else(|| panic!("the window stays open"));
    assert_eq!(v.page, LibraryPage::Tools, "the tool opens on the tool list");
    assert_eq!(v.open_tool(), Some(name.as_str()), "the tool is open in the editor");
    assert_eq!(st.history.done_len(), done, "browsing holders lands no command");
    assert!(st.pending.is_empty(), "and queues none");
}

#[test]
fn the_machine_taper_comes_first_and_a_taper_filters_the_list() {
    let rows = holders::rows();
    assert!(rows.len() >= 40, "the built-in library: {} holders", rows.len());
    let tapers = holders::tapers(&rows, Some("bt40"));
    assert_eq!(tapers.first().copied(), Some("BT40"), "the machine's taper first: {tapers:?}");
    let unsorted = holders::tapers(&rows, None);
    assert_eq!(tapers.len(), unsorted.len(), "every taper stays");
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    // Each taper is a group row; the first group is open.
    let labels: Vec<String> = h.state().state.tool_list.holders.view().groups.iter().map(|g| g.label.clone()).collect();
    assert!(labels.len() == tapers.len() && labels.iter().any(|l| l.starts_with("CAT40")), "{labels:?}");
    assert!(!has(&h, "CAT40 ER32"), "a closed group shows no holder");
    library_window(&h).get_by_role_and_label(Role::DisclosureTriangle, "CAT40").scroll_to_me();
    h.run_steps(10);
    library_window(&h).get_by_role_and_label(Role::DisclosureTriangle, "CAT40").click();
    h.run_steps(3);
    assert!(has(&h, "CAT40 ER32"), "a click opens the group");
}

/// The sources and the item actions: a shipped holder is read-only and has a
/// copy, "In project" lists the holders that the document has or uses, and a
/// holder that no tool uses is removed in one undo step.
#[test]
fn a_copy_of_a_shipped_holder_is_the_documents_and_can_be_removed() {
    use egui_kittest::kittest::NodeT;
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    filter_to_holder(&mut h);
    click_window_button(&mut h, HOLDER);
    let shows = |h: &H, l: &str| library_window(h).query_by_role_and_label(Role::Button, l).is_some_and(|n| !n.accesskit_node().is_disabled());
    assert!(shows(&h, item_actions::OPEN) && !shows(&h, item_actions::EDIT), "a shipped holder is read-only");
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, item_actions::DUPLICATE);
    assert_eq!(h.state().state.history.done_len(), done + 1, "the copy is one undo step");
    click_window_button(&mut h, crate::egui_app::tool_library_dialog::frame::BACK);
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.holders.browse.source = holder_shelf::SOURCES.iter().position(|s| *s == "In project").expect("the source");
        v.holders.filter.clear();
    }
    h.run_steps(3);
    let view = h.state().state.tool_list.holders.view();
    assert_eq!(view.groups.first().map(|g| (g.label.as_str(), g.rows.len())), Some((holders::USER_HOLDERS, 1)));
    click_window_button(&mut h, HOLDER);
    assert!(shows(&h, item_actions::EDIT));
    library_window(&h).get_by_role_and_label(Role::ComboBox, item_actions::MORE).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, holder_shelf::REMOVE).click();
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), done + 2, "status: {}", h.state().state.status);
    assert!(h.state().state.tool_list.holders.view().groups.is_empty(), "the document holds no holder");
}

/// #2238: a still frame builds no row of the Holders page.
#[test]
fn a_still_frame_builds_no_holder_row() {
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    h.run_steps(3);
    let b = h.state().state.tool_list.holders.builds;
    h.run_steps(10);
    assert_eq!(h.state().state.tool_list.holders.builds, b);
    filter_to_holder(&mut h);
    assert_eq!(h.state().state.tool_list.holders.builds, b + 1, "a search builds them once");
}

#[test]
fn a_still_frame_builds_no_holder_outline() {
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    filter_to_holder(&mut h);
    click_window_button(&mut h, HOLDER);
    let b = holder_view::builds();
    h.run_steps(3);
    assert_eq!(holder_view::builds(), b, "a still frame builds no outline");
    // A changed input (the dimension toggle) builds it once, then holds.
    library_window(&h).get_by_label(holder_view::DIMS).click();
    h.run_steps(2);
    let b1 = holder_view::builds();
    assert!(b1 > b, "the toggle builds the outline again");
    h.run_steps(3);
    assert_eq!(holder_view::builds(), b1, "and then holds");
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.holders.hide_dims), "the toggle is view state");
}
