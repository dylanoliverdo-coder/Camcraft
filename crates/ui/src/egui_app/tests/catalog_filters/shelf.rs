//! Flow v2 slice 34a: the tool library's list pages on the shared scaffold,
//! through the real shell: the window opens on the document's tools, the
//! Library page groups the tools by category, "Fits <setup>" hides the
//! tools of another machine kind and says how many, "Add to document" adds
//! one tool and keeps the window open, and each cell stands whole at the
//! initial width (#7023). A flute length never hides or marks a tool (D33).
//! Gate map: covers ui::egui_app::tool_library_dialog and
//! ui::egui_app::library_view.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::machines_pane::click_steps;
use super::super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::tool_library_dialog::shelf_rows::{self as rows, SOURCES, View};
use crate::egui_app::tool_library_dialog::{item_actions, list, tool_card};
use crate::state::{CommandKind, ToolSource};

/// The shell at `size` with a setup and the library window open.
fn open_at(size: Vec2) -> H {
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(4);
    h
}

/// The Library page of that window, by its page tab.
fn library(size: Vec2) -> H {
    let mut h = open_at(size);
    to_page(&mut h, "Library");
    h
}

fn to_page(h: &mut H, page: &str) {
    let at = h.get_by_role_and_label(Role::Tab, page).rect().center();
    click_steps(h, at);
}

fn view(h: &H) -> std::rc::Rc<View> {
    h.state().state.tool_list.shelf.view()
}

fn names(v: &View) -> Vec<String> {
    v.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.name.clone())).collect()
}

fn click_row(h: &mut H, name: &str) {
    h.get_by_role_and_label(Role::Button, name).scroll_to_me();
    h.run_steps(8);
    let at = h.get_by_role_and_label(Role::Button, name).rect().center();
    click_steps(h, at);
}

fn off(h: &H, label: &str) -> bool {
    library_window(h).get_by_role_and_label(Role::Button, label).accesskit_node().is_disabled()
}

/// Each cell of the row `name` that states something stands in the row, whole:
/// not cut by its column and not elided.
fn assert_row_whole(h: &H, name: &str, columns: &[usize]) {
    let band = library_window(h).get_by_role_and_label(Role::Button, name).rect();
    let v = view(h);
    let (_, r) = v.row(name).unwrap_or_else(|| panic!("a row for {name}"));
    let painted = super::super::page_layout_1366::texts(h);
    for &column in columns {
        let cell = r.cells[column].as_str();
        assert!(!cell.is_empty(), "{name}: column {column} states something");
        let whole = painted.iter().any(|(t, at, clip, elided)| t == cell && band.y_range().contains(at.center().y) && band.x_range().contains(at.center().x) && !elided && clip.expand(1.0).contains_rect(*at));
        assert!(whole, "{name}: {cell:?} of column {column} is whole in {band:?}: {:?}", painted.iter().filter(|(t, ..)| t == cell).collect::<Vec<_>>());
    }
}

/// The named layout check of the window: the pages, the header row, the heads
/// left to right, the table left of the detail and the footer under both, at
/// the two small screens; each head is whole, and so is
/// each cell of a shipped tool and of a tool that the document has.
#[test]
fn layout_window_tool_library_list_pages() {
    let _g = snapshot_guard();
    for size in [Vec2::new(1366.0, 768.0), Vec2::new(1280.0, 720.0)] {
        let mut h = library(size);
        click_row(&mut h, "EM-0800-4FL");
        let win = library_window(&h).rect();
        assert!(h.ctx.content_rect().contains_rect(win), "{size:?}: the window {win:?} is on the screen");
        let row = |names: &[(Role, &str)]| {
            let win = library_window(&h);
            let rects: Vec<egui::Rect> = names.iter().map(|(role, n)| win.query_all_by_role_and_label(*role, n).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap_or_else(|| panic!("{n}")).rect()).collect();
            for (pair, (_, name)) in rects.windows(2).zip(&names[1..]) {
                assert!(pair[0].right() <= pair[1].left() + 1.0, "{size:?}: {name} right of the one before it: {pair:?}");
                assert!((pair[0].center().y - pair[1].center().y).abs() < 4.0, "{size:?}: {name} in one row: {pair:?}");
            }
            rects.iter().for_each(|r| assert!(win.rect().contains_rect(*r), "{size:?}: {r:?} in the window"));
            rects[0]
        };
        let pages = row(&[(Role::Tab, "This document"), (Role::Tab, "Library"), (Role::Tab, "Holders")]);
        let head = row(&[(Role::TextInput, list::SEARCH), (Role::Button, "All"), (Role::Button, "Shipped"), (Role::Button, "My tools"), (Role::Button, "In project"), (Role::Button, "Favourites"), (Role::CheckBox, "Fits Setup1"), (Role::Button, "Refresh")]);
        let heads = row(&["Name", "Ø mm", "Flute mm", "Fl.", "Material", "T", "State"].map(|n| (Role::Button, n)));
        let foot = row(&[
            (Role::ComboBox, item_actions::NEW), (Role::Button, item_actions::DUPLICATE), (Role::Button, item_actions::OPEN),
            (Role::Button, item_actions::IMPORT), (Role::ComboBox, item_actions::MORE), (Role::Button, "Close"), (Role::Button, list::ADD),
        ]);
        let close = row(&[(Role::Button, "Close")]);
        assert!(pages.bottom() <= head.top() && head.bottom() <= heads.top() && heads.bottom() < foot.top(), "{size:?}: top to bottom");
        let state = h.get_by_role_and_label(Role::Button, "State").rect();
        for words in ["Geometry", tool_card::TO_SCALE, tool_card::NOT_YET] {
            let r = library_window(&h).query_all_by_label(words).next().unwrap_or_else(|| panic!("the card says {words}")).rect();
            assert!(r.left() > state.right() && win.contains_rect(r), "{size:?}: {words} {r:?} in the card");
        }
        let sizes = [rows::NAME, rows::DIAMETER, rows::FLUTE, rows::FLUTES, rows::MATERIAL];
        assert_row_whole(&h, "EM-0800-4FL", &sizes);
        super::super::fit_rule::assert_reachable(&mut h, "Tool library", win, &[list::ADD, item_actions::NEW, item_actions::MORE, list::SEARCH]);
        // The footer's Close shares its name with the title row's and with the
        // Close of the page behind the window: its own columns name it.
        use super::super::fit_rule::{Which, assert_reachable_as};
        assert_reachable_as(&mut h, "Tool library footer", close.expand(2.0), Role::Button, Which::Lowest, "Close");
        click_row(&mut h, "EM-0600-4FL");
        assert_row_whole(&h, "EM-0600-4FL", &[&sizes[..], &[rows::T, rows::STATE]].concat());
    }
}

/// The window opens on the document's tools, T1 first, in one plain list; a
/// document without a tool opens on the library with the cursor in the
/// search box.
#[test]
fn the_window_opens_on_the_documents_tools_t1_first() {
    let mut h = open_at(Vec2::new(1366.0, 768.0));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0800").map(|(_, t)| t).expect("catalog");
    h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool { name: "DR-0800".into(), tool });
    h.run_steps(4);
    assert_eq!(h.state().state.tool_library.as_ref().map(|v| v.source), Some(ToolSource::Document));
    library_window(&h).get_by_role_and_label(Role::CheckBox, list::GROUP).click();
    h.run_steps(3);
    let v = view(&h);
    assert_eq!((v.groups.len(), v.groups[0].label.as_str()), (1, ""), "the check is off: one list, no group row");
    let numbers: Vec<u32> = v.groups[0].rows.iter().filter_map(|r| r.cells[rows::T].parse().ok()).collect();
    assert!(numbers.len() >= 2 && numbers.windows(2).all(|w| w[0] < w[1]), "T1 first: {numbers:?}");

    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::blank());
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Tool(String::new()));
    h.run_steps(4);
    assert_eq!(h.state().state.tool_library.as_ref().map(|v| v.source), Some(ToolSource::Catalog), "nothing to list: the library");
    assert!(library_window(&h).get_by_role_and_label(Role::TextInput, list::SEARCH).is_focused());
}

/// "Fits" compares the machine kind only: a mill hides the turning inserts and
/// says how many; one click shows them; a short flute hides nothing.
#[test]
fn fits_hides_the_other_machine_kinds_and_says_how_many() {
    let mut h = library(Vec2::new(1366.0, 768.0));
    let all = h.state_mut().state.tool_hits(ToolSource::Catalog, "").rows.clone();
    let to = rows::target(&h.state().state);
    let setup = to.words.clone();
    let unfit: Vec<String> = all.iter().filter(|r| !rows::fits(r, &to)).map(|r| r.name.clone()).collect();
    assert!(!unfit.is_empty() && unfit.len() < all.len(), "the catalog has tools for other machines");
    let v = view(&h);
    assert_eq!(v.count, format!("{} of {} tools · {} do not fit {setup}", all.len() - unfit.len(), all.len(), unfit.len()));
    assert!(names(&v).iter().all(|n| !unfit.contains(n)));
    let shortest = all.iter().filter(|r| rows::fits(r, &to)).min_by(|a, b| a.tool.flute_len.total_cmp(&b.tool.flute_len)).expect("a tool");
    assert!(names(&v).contains(&shortest.name), "a flute length hides no tool");
    library_window(&h).get_by_role_and_label(Role::CheckBox, "Fits Setup1").click();
    h.run_steps(3);
    assert_eq!(view(&h).count, format!("{} tools", all.len()), "one click lifts it");
    assert_eq!(names(&view(&h)).len(), all.len());
    assert!(h.state().state.pending.is_empty(), "a filter is no command");
}

/// "Fits" is on only when the window opens for a setup, and a tool that the
/// document has keeps its row on the Library page whatever its kind.
#[test]
fn fits_needs_a_setup_and_never_loses_a_tool_of_the_document() {
    let mut none = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    none.run_steps(3);
    crate::egui_app::tests::view_menu::open_tools(&mut none);
    none.run_steps(4);
    to_page(&mut none, "Library");
    let all = none.state_mut().state.tool_hits(ToolSource::Catalog, "").rows.clone();
    assert_eq!(view(&none).count, format!("{} tools", all.len()), "no setup: nothing is hidden");
    let mut h = library(Vec2::new(1366.0, 768.0));
    let to = rows::target(&h.state().state);
    let unfit: Vec<_> = all.iter().filter(|r| !rows::fits(r, &to) && !r.in_document).cloned().collect();
    let Some(first) = unfit.first() else { panic!("the catalog has a tool of another machine kind") };
    assert!(!names(&view(&h)).contains(&first.name), "{} is hidden before it is added", first.name);
    h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool { name: first.name.clone(), tool: first.tool.clone() });
    h.run_steps(4);
    assert!(names(&view(&h)).contains(&first.name), "{} is in the document now: it keeps its row", first.name);
    assert!(view(&h).count.ends_with(&format!("{} do not fit Setup1", unfit.len() - 1)), "{}", view(&h).count);
}

/// "Add to document" adds the selected tool in one undo step and keeps the
/// window; the row then shows its number, and the action says why it waits.
#[test]
fn add_to_document_is_one_undo_step_and_keeps_the_window() {
    let mut h = library(Vec2::new(1366.0, 768.0));
    assert!(off(&h, list::ADD), "nothing is selected");
    h.get_by_label("Select a tool first");
    let before = h.state().state.tool_names();
    click_row(&mut h, "EM-0800-4FL");
    library_window(&h).get_by_role_and_label(Role::Button, list::ADD).click();
    h.run_steps(4);
    let st = &h.state().state;
    assert_eq!(st.tool_names().len(), before.len() + 1, "status: {}", st.status);
    assert!(st.tool_library.is_some(), "the window stays: a user adds several tools");
    let number = camcraft_app::tool_numbers::number_of(&st.world, "EM-0800-4FL").expect("a number");
    let v = view(&h);
    let cells = v.row("EM-0800-4FL").map(|(_, r)| (r.cells[rows::T].clone(), r.cells[rows::STATE].clone()));
    assert_eq!(cells, Some((number.to_string(), rows::IN_PROJECT_WORD.to_owned())));
    assert!(off(&h, list::ADD));
    h.get_by_label(&format!("The document has this tool as T{number}"));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(h.state().state.tool_names(), before, "one undo removes it");
    assert!(!off(&h, list::ADD), "and it can be added again");
}

/// The sources: Shipped is the catalog, In project the tools of it that the
/// document has. A tool that an operation uses reads "in use".
#[test]
fn the_sources_and_the_state_words_follow_the_document() {
    let mut h = library(Vec2::new(1366.0, 768.0));
    let mine = h.state().state.tool_names();
    let at = SOURCES.iter().position(|s| *s == "In project").expect("the source");
    h.get_by_role_and_label(Role::Button, SOURCES[at]).click();
    h.run_steps(3);
    let shown = names(&view(&h));
    assert!(!shown.is_empty() && shown.iter().all(|n| mine.contains(n)), "{shown:?} of {mine:?}");
    let used = rows::uses(&h.state().state);
    to_page(&mut h, "This document");
    let v = view(&h);
    for name in &mine {
        let n = used.iter().find(|(t, _)| t == name).map_or(0, |(_, n)| *n);
        let want = if n == 0 { rows::IN_PROJECT_WORD } else { rows::IN_USE };
        assert_eq!(v.row(name).map(|(_, r)| (r.cells[rows::STATE].clone(), r.cells[rows::USED].clone())), Some((want.to_owned(), rows::operations(n))), "{name}");
    }
}

/// A suppressed operation still names its tool and holds its removal: the
/// library reads "in use", while the table of the setup lists the active
/// operations alone (#8885).
#[test]
fn a_tool_of_a_suppressed_operation_is_still_in_use() {
    let mut h = library(Vec2::new(1366.0, 768.0));
    let tool = {
        let st = &mut h.state_mut().state;
        let e = camcraft_app::model::find_by_name(&st.world, "Contour1").expect("the seeded operation");
        let tool = camcraft_app::model::operation_of(&st.world, &e).expect("op").tool;
        st.pending.push_back(CommandKind::SuppressOperation { name: "Contour1".into(), suppressed: true });
        tool
    };
    h.run_steps(4);
    assert!(camcraft_app::tool_list::for_setup(&h.state().state.world, None).iter().all(|r| r.tool != tool), "not in the list of the setup");
    to_page(&mut h, "This document");
    let v = view(&h);
    assert_eq!(v.row(&tool).map(|(_, r)| (r.cells[rows::STATE].clone(), r.cells[rows::USED].clone())), Some((rows::IN_USE.to_owned(), rows::operations(1))));
    assert!(v.groups.iter().filter(|g| g.label == rows::UNUSED).all(|g| g.rows.iter().all(|r| r.name != tool)), "nor among the unused ones");
}

/// The item actions follow the page: a shipped tool is read-only, a tool of
/// the document opens in the editor and is removed after a question.
#[test]
fn a_shipped_tool_is_read_only_and_a_document_tool_is_edited_and_removed() {
    let mut h = library(Vec2::new(1366.0, 768.0));
    click_row(&mut h, "EM-0800-4FL");
    assert!(library_window(&h).query_by_role_and_label(Role::Button, item_actions::EDIT).is_none(), "a shipped tool has no Edit");
    assert!(!off(&h, item_actions::OPEN) && off(&h, item_actions::DUPLICATE));
    to_page(&mut h, "This document");
    let name = h.state().state.tool_names().into_iter().next().expect("a seeded tool");
    click_row(&mut h, &name);
    library_window(&h).get_by_role_and_label(Role::ComboBox, item_actions::MORE).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, item_actions::REMOVE).click();
    h.run_steps(3);
    assert_eq!(h.state().state.tool_library.as_ref().and_then(|v| v.tool_delete_ask.clone()).as_deref(), Some(name.as_str()), "it asks first");
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(h.state().state.tool_names().contains(&name));
    library_window(&h).get_by_role_and_label(Role::Button, item_actions::EDIT).click();
    h.run_steps(3);
    assert_eq!(h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()), Some(name.as_str()));
}

/// #2238: a still frame builds no row on either page; a change of the sort
/// builds them once.
#[test]
fn a_still_frame_builds_no_row_on_either_page() {
    let mut h = library(Vec2::new(1366.0, 768.0));
    for page in ["Library", "This document"] {
        to_page(&mut h, page);
        h.run_steps(5);
        let before = h.state().state.tool_list.shelf.builds;
        h.run_steps(10);
        assert_eq!(h.state().state.tool_list.shelf.builds, before, "{page}: a still frame");
        library_window(&h).get_by_role_and_label(Role::Button, "Name").click();
        h.run_steps(5);
        assert_eq!(h.state().state.tool_list.shelf.builds, before + 1, "{page}: a sort builds once");
    }
}

/// The columns of sizes sort by their value: 6 before 10, 0.5 before 3.175.
#[test]
fn a_size_column_sorts_by_its_value() {
    let mut h = library(Vec2::new(1366.0, 768.0));
    h.state_mut().state.tool_search = "mm".to_owned();
    h.state_mut().state.tool_search.clear();
    library_window(&h).get_by_role_and_label(Role::Button, "Ø mm").click();
    h.run_steps(4);
    for g in &view(&h).groups {
        let d: Vec<f64> = g.rows.iter().filter_map(|r| r.cells[rows::DIAMETER].parse().ok()).collect();
        assert_eq!(d.len(), g.rows.len());
        assert!(d.windows(2).all(|w| w[0] <= w[1]), "{}: {d:?}", g.label);
    }
}

/// "Group by machine": the tools stand under the machine whose setups use
/// them, a tool that two machines use under both, and a tool that no
/// operation uses in a group of its own. No tool number changes.
#[test]
fn the_documents_tools_stand_under_the_machine_that_carries_them() {
    use camcraft_app::machine::library::MachineSource;
    let mut h = open_at(Vec2::new(1366.0, 768.0));
    let numbers = |h: &H| camcraft_app::tool_numbers::numbers(&h.state().state.world).unwrap_or_default();
    let before = numbers(&h);
    for kind in [
        CommandKind::SetupOwnMachine { setup: "Setup1".into(), own: true },
        CommandKind::UseCatalogueMachine(MachineSource::Builtin("Haas DM-1")),
    ] {
        h.state_mut().state.pending.push_back(kind);
        h.run_steps(4);
    }
    let found = camcraft_app::tool_machines::of(&h.state().state.world);
    let v = view(&h);
    for c in &found {
        let g = v.groups.iter().find(|g| g.label == c.label()).unwrap_or_else(|| panic!("a group row for {:?}", c.label()));
        assert!(g.rows.iter().all(|r| c.tools.contains(&r.name)) && g.rows.len() == c.tools.len(), "{c:?}: {:?}", g.rows);
    }
    let carried = |n: &str| found.iter().any(|c| c.tools.iter().any(|t| t == n));
    let free: Vec<String> = h.state().state.tool_names().into_iter().filter(|n| !carried(n)).collect();
    let group = v.groups.iter().find(|g| g.label == rows::UNUSED);
    assert_eq!(group.map_or(0, |g| g.rows.len()), free.len(), "{free:?}");
    assert_eq!(numbers(&h), before, "the grouping changes no tool number");
}
