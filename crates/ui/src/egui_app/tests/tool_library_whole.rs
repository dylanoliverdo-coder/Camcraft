//! An open tool or holder takes the whole library window (the user, 24 Dec):
//! the list goes, the fields stand in one column and the drawing takes the
//! room beside them. "‹ List" and Escape go back to the same row, search and
//! scroll place; Escape never writes and never drops a draft. A shipped item
//! opens read-only, and Duplicate makes the copy.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own tests over the AccessKit tree and our own state.

#[path = "tool_library_new_tool.rs"]
mod new_tool;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::tool_library_editor::{H, click_window_button, draft, library_window, open_in_window, two_tools};
use super::tool_library_holders_ui::{filter_to_holder, open_holders};
use super::tool_library_mockup::HOLDER;
use super::*;
use crate::egui_app::tool_library_dialog::{PAGES, frame, holder_view, item_actions, list, side_view, whole};
use crate::state::ToolSource;

fn has(h: &H, label: &str) -> bool {
    library_window(h).query_all_by_label(label).next().is_some()
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_steps(4);
}

fn open(h: &H) -> Option<String> {
    h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned)
}

fn steps(h: &H) -> usize {
    h.state().state.history.done_len()
}

/// The list page is on the screen: its pages and its search.
fn on_list(h: &H) -> bool {
    PAGES.iter().all(|p| library_window(h).query_by_role_and_label(Role::Tab, p).is_some()) && !has(h, frame::BACK)
}

fn row(h: &H, name: &str) -> egui::Rect {
    library_window(h).query_all_by_role_and_label(Role::Button, name).next().unwrap_or_else(|| panic!("no row {name}")).rect()
}

fn holders_open(h: &mut H) {
    open_holders(h);
    filter_to_holder(h);
    click_window_button(h, HOLDER);
}

/// The tools of the document, with the search `text` typed.
fn tools_open(h: &mut H, text: &str) -> (String, String) {
    let (a, b) = two_tools(h);
    crate::egui_app::tests::view_menu::open_tools(h);
    h.run_steps(3);
    click_window_button(h, PAGES[0]);
    h.state_mut().state.tool_search = text.to_owned();
    h.run_steps(3);
    (a, b)
}

#[test]
fn an_open_tool_takes_the_window_and_the_list_comes_back_as_it_was() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (_, b) = tools_open(&mut h, "e");
    let at = row(&h, &b);
    let done = steps(&h);
    for back in [true, false] {
        click_window_button(&mut h, &b);
        click_window_button(&mut h, item_actions::EDIT);
        assert_eq!(open(&h).as_deref(), Some(b.as_str()));
        assert!(!on_list(&h) && !has(&h, list::SEARCH) && has(&h, frame::BACK), "the list is gone");
        if back { click_window_button(&mut h, frame::BACK) } else { press(&mut h, Key::Escape) }
        assert_eq!(open(&h), None);
        let v = h.state().state.tool_library.as_ref().expect("the window stays open");
        assert_eq!((v.source, v.shelf.document.selected.as_deref()), (ToolSource::Document, Some(b.as_str())));
        assert_eq!(h.state().state.tool_search, "e", "the search stays");
        assert!(on_list(&h));
        assert!((row(&h, &b).top() - at.top()).abs() < 1.0, "the scroll place stays");
    }
    assert_eq!(steps(&h), done, "view state: no command");
}

/// A draft: Escape neither writes nor drops it. While a field is typed in, the
/// first Escape ends the typing.
#[test]
fn escape_leaves_an_open_tool_only_without_a_draft() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (a, _) = two_tools(&mut h);
    open_in_window(&mut h, &a);
    let done = steps(&h);
    let typed = draft(&mut h).diameter + 0.5;
    draft(&mut h).diameter = typed;
    h.run_steps(2);
    press(&mut h, Key::Escape);
    assert_eq!((open(&h).as_deref(), steps(&h)), (Some(a.as_str()), done));
    assert!((draft(&mut h).diameter - typed).abs() < 1e-12, "the draft stays");
    click_window_button(&mut h, frame::REVERT);
    library_window(&h).get_by_role_and_label(Role::TextInput, "Name").click();
    h.run_steps(3);
    press(&mut h, Key::Escape);
    assert_eq!(open(&h).as_deref(), Some(a.as_str()), "the first press ends the typing");
    press(&mut h, Key::Escape);
    assert_eq!((open(&h), steps(&h)), (None, done));
}

/// The draft of a new tool is not dropped by a key.
#[test]
fn escape_keeps_the_draft_of_a_new_tool() {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    click_window_button(&mut h, item_actions::NEW_TOOL);
    press(&mut h, Key::Escape);
    assert!(h.state().state.library_draft_is_new());
    click_window_button(&mut h, frame::CANCEL);
    assert!(!h.state().state.library_draft_is_new() && on_list(&h));
}

#[test]
fn a_shipped_holder_opens_read_only_and_duplicate_opens_the_copy() {
    let mut h = shell_harness();
    h.run_steps(2);
    holders_open(&mut h);
    let done = steps(&h);
    for back in [true, false] {
        click_window_button(&mut h, item_actions::OPEN);
        assert!(!on_list(&h) && has(&h, holder_view::SHIPPED) && has(&h, "ER32 collet") && has(&h, holder_view::DIMS));
        for key in [Key::Delete, Key::Backspace, Key::Enter] {
            press(&mut h, key);
        }
        assert!(has(&h, frame::BACK) && steps(&h) == done, "a key changes nothing");
        if back { click_window_button(&mut h, frame::BACK) } else { press(&mut h, Key::Escape) }
        assert!(on_list(&h));
        let v = h.state().state.tool_library.as_ref().expect("the window");
        assert_eq!((v.holders.open.as_deref(), v.shelf.note.as_deref()), (Some(HOLDER), None), "Delete of before does not act on the list");
    }
    // Enter on the selected row opens it too.
    library_window(&h).query_all_by_role_and_label(Role::Button, HOLDER).next().expect("the row").focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert!(has(&h, whole::COPY_HOLDER) && has(&h, frame::BACK));
    click_window_button(&mut h, item_actions::DUPLICATE);
    assert_eq!(steps(&h), done + 1, "the copy is one undo step");
    let v = h.state().state.tool_library.as_ref().expect("the window");
    assert!(v.component_edit.as_ref().is_some_and(|d| d.shape.is_some()), "the copy opens in its form");
}

/// A tool of the Library page: "Open" shows it, "Add to document" takes it.
#[test]
fn a_library_tool_opens_read_only_and_can_be_added() {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    click_window_button(&mut h, PAGES[1]);
    let taken = h.state().state.tool_names();
    let (name, _) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| n.starts_with("EM-") && !taken.iter().any(|t| t == n)).expect("a shipped mill");
    h.state_mut().state.tool_search = name.to_owned();
    h.run_steps(3);
    assert!(library_window(&h).get_by_role_and_label(Role::Button, item_actions::OPEN).accesskit_node().is_disabled(), "nothing is selected");
    click_window_button(&mut h, name);
    click_window_button(&mut h, item_actions::OPEN);
    assert!(!on_list(&h) && has(&h, name) && has(&h, "Side"));
    let done = steps(&h);
    press(&mut h, Key::Delete);
    assert_eq!(steps(&h), done);
    click_window_button(&mut h, list::ADD);
    assert_eq!(steps(&h), done + 1);
    assert!(h.state().state.tool_names().iter().any(|t| t == name));
    click_window_button(&mut h, frame::BACK);
    assert!(on_list(&h));
    assert_eq!(h.state().state.tool_search, name);
}

/// "Open holder" leaves the tool editor's draft alone: the way back to the
/// tools shows it again.
#[test]
fn the_holders_page_keeps_the_draft_of_the_open_tool() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (a, _) = two_tools(&mut h);
    open_in_window(&mut h, &a);
    let typed = draft(&mut h).diameter + 0.5;
    draft(&mut h).diameter = typed;
    h.run_steps(2);
    let done = steps(&h);
    h.state_mut().state.open_holder_in_library(Some(HOLDER));
    h.run_steps(4);
    assert!(on_list(&h));
    click_window_button(&mut h, PAGES[0]);
    assert_eq!((open(&h).as_deref(), steps(&h)), (Some(a.as_str()), done));
    assert!((draft(&mut h).diameter - typed).abs() < 1e-12, "the draft is there");
    h.state_mut().state.open_holder_in_library(Some(HOLDER));
    h.run_steps(4);
    click_window_button(&mut h, PAGES[1]);
    h.run_steps(3);
    assert_eq!((open(&h), steps(&h)), (None, done + 1), "another page applies the draft, as the leave law says");
}

/// The drawing beside the fields, on a small and a large screen; on a narrow
/// one it stands under them. The window takes more of a large screen.
#[test]
fn the_drawing_takes_the_room_that_the_fields_leave() {
    use crate::egui_app::library_view::frame::{card, card_of};
    for (screen, least, wide) in [((1366.0, 768.0), (450.0, 380.0), 1318.0), ((1920.0, 1080.0), (700.0, 650.0), 1680.0)] {
        let mut h = Harness::builder().with_size(Vec2::new(screen.0, screen.1)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(3);
        let (a, _) = two_tools(&mut h);
        open_in_window(&mut h, &a);
        let (_, size) = side_view::drawn();
        assert!(size.x >= least.0 && size.y >= least.1, "{screen:?}: the drawing is {size:?}");
        let win = library_window(&h).rect();
        assert!((win.width() - wide).abs() < 4.0 && (win.center().x - screen.0 / 2.0).abs() < 3.0, "{win:?} on {screen:?}");
        // The drawing stands still while the fields scroll.
        let place = |h: &H| ["3D", "Go to Cutting data", "Go to Details"].map(|l| library_window(h).get_by_label(l).rect());
        let at = place(&h);
        let row = library_window(&h).get_by_role_and_label(Role::Button, frame::BACK).rect();
        assert!(at[1..].iter().all(|r| row.y_range().contains(r.center().y) && win.contains_rect(*r)), "in the top row, in the window: {at:?}");
        assert!(at[0].top() - row.bottom() < 30.0, "the page starts under the one row: {at:?} {row:?}");
        for (to, shows) in [("Go to Details", "Details"), ("Go to Cutting data", "Cutting data")] {
            library_window(&h).get_by_role_and_label(Role::Button, to).click();
            h.run_steps(30);
            assert_eq!(place(&h), at, "the buttons stay too, so each one can be used from everywhere");
            let head = library_window(&h).get_by_role_and_label(Role::DisclosureTriangle, shows).rect();
            assert!(head.top() > at[1].bottom() && head.bottom() < library_window(&h).get_by_role_and_label(Role::Button, frame::APPLY).rect().top(), "{shows}: {head:?}");
        }
    }
    let big = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(2560.0, 1440.0));
    assert!(card_of(big, true).width() > card(big).width() && card_of(big, false) == card(big));
    assert!(whole::columns(639.0, false).is_none(), "a narrow window puts the drawing under the fields");
    for room in [640.0, 1226.0, 1650.0, 3000.0] {
        for table in [false, true] {
            let (fields, drawing) = whole::columns(room, table).expect("beside");
            assert!((300.0..=720.0).contains(&fields) && drawing >= 320.0 && fields + drawing <= room, "{room}, {table}: {fields} and {drawing}");
        }
    }
}

/// A door to another page shows its list, not an item that was open before.
#[test]
fn another_door_starts_with_the_list() {
    let mut h = shell_harness();
    h.run_steps(2);
    holders_open(&mut h);
    click_window_button(&mut h, item_actions::OPEN);
    assert!(!on_list(&h));
    h.state_mut().state.open_holder_in_library(Some(HOLDER));
    h.run_steps(4);
    assert!(on_list(&h), "the list, with the holder selected");
}

/// A chuck on a straight shank states no shank size, so it has no copy.
#[test]
fn a_holder_without_a_taper_has_no_duplicate() {
    use crate::egui_app::tool_library_dialog::holders;
    let name = holders::rows().iter().find(|r| r.entry.taper.is_none()).expect("a straight-shank chuck").name.clone();
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    h.state_mut().state.open_holder_in_library(Some(&name));
    h.run_steps(4);
    click_window_button(&mut h, item_actions::OPEN);
    assert!(has(&h, holder_view::SHIPPED) && !has(&h, whole::COPY_HOLDER));
    assert!(library_window(&h).get_by_role_and_label(Role::Button, item_actions::DUPLICATE).accesskit_node().is_disabled());
}

/// The table of a component stack has its width on a small screen too: its
/// buttons stand in the column of the fields.
#[test]
fn the_stack_table_fits_beside_the_drawing_on_a_small_screen() {
    use super::tool_library_components as parts;
    use crate::egui_app::tool_library_dialog::stack;
    let mut h = Harness::builder().with_size(Vec2::new(1100.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    parts::shop(&mut h, true);
    open_in_window(&mut h, parts::A);
    library_window(&h).get_by_role_and_label(Role::Button, "Go to Holder").click();
    h.run_steps(40);
    let (swap, side) = (library_window(&h).get_by_label(&stack::swap_label("fly-25")).rect(), library_window(&h).get_by_label("Side").rect());
    assert!(swap.right() < side.left(), "{swap:?} left of the drawing {side:?}");
}

/// A list of more rows than the window: the row of the tool that was open stands
/// where it stood, not in the middle.
#[test]
fn a_long_list_does_not_scroll_on_the_way_back() {
    let mut h = shell_harness();
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    let more: Vec<_> = camcraft_app::tools::catalog().into_iter().filter(|(n, _)| n.starts_with("EM-") || n.starts_with("DR-")).take(40).collect();
    for (name, tool) in more {
        st.pending.push_back(CommandKind::AddCatalogTool { name: name.into(), tool });
    }
    h.run_steps(6);
    let names = h.state().state.tool_names();
    assert!(names.len() > 24, "more than the window shows: {}", names.len());
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    click_window_button(&mut h, PAGES[0]);
    // The list at its end, and a row near its top: not the middle.
    let last = names.iter().max_by(|a, b| row(&h, a).top().total_cmp(&row(&h, b).top())).expect("a tool").clone();
    library_window(&h).query_all_by_role_and_label(Role::Button, &last).next().expect("the last row").scroll_to_me();
    h.run_steps(60);
    let head = library_window(&h).get_by_role_and_label(Role::CheckBox, list::GROUP).rect().bottom() + 60.0;
    let name = names.iter().filter(|n| row(&h, n).top() > head).min_by(|a, b| row(&h, a).top().total_cmp(&row(&h, b).top())).expect("a row in view").clone();
    let name = &name;
    library_window(&h).query_all_by_role_and_label(Role::Button, name).next().expect("the row").click();
    h.run_steps(4);
    let at = row(&h, name);
    click_window_button(&mut h, item_actions::EDIT);
    assert_eq!(open(&h).as_deref(), Some(name.as_str()));
    click_window_button(&mut h, frame::BACK);
    h.run_steps(60);
    assert!((row(&h, name).top() - at.top()).abs() < 1.0, "{at:?} and {:?}", row(&h, name));
}
