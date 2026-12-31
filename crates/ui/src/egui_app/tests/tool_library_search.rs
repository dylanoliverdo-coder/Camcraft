//! #4335 (U9 of #3663): the tool list's one search box. In each source
//! (Document, My library, Catalog) it finds by one term, by two terms
//! (AND), by a diameter, shows the "no match" text for no match, and Esc
//! clears it; the count follows. The part number (#898) is matched too.
//! State keeps the rows and the hits: a still frame builds nothing, and a
//! changed tool or a changed text builds once. The search is view state:
//! it queues no command.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::accesskit::Role;

use super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::tool_library_dialog::components;
use crate::egui_app::tool_library_dialog::list::{NO_MATCH, SEARCH};
use crate::state::ToolSource;

// #7024: the Holder and Gauge cells of a Document row.
#[path = "tool_library_search/holder_cells.rs"]
mod holder_cells;

/// The window open on `source`, with no tool open in the editor.
fn open_on(source: ToolSource) -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(2);
    h.state_mut().state.close_tool_in_library();
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.source = source;
    }
    h.run_steps(3);
    h
}

/// The name of the search box of the page that the window shows.
fn box_name(h: &H) -> &'static str {
    let components = h.state().state.tool_library.as_ref().is_some_and(|v| v.source == ToolSource::Library);
    if components { components::SEARCH } else { SEARCH }
}

/// Type `text` into the search box in place of what it holds.
fn search(h: &mut H, text: &str) {
    let name = box_name(h);
    library_window(h).get_by_role_and_label(Role::TextInput, name).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    library_window(h).get_by_role_and_label(Role::TextInput, name).type_text(text);
    h.run_steps(3);
}

/// Esc in the focused search box.
fn escape(h: &mut H) {
    let name = box_name(h);
    library_window(h).get_by_role_and_label(Role::TextInput, name).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

fn has(h: &H, label: &str) -> bool {
    library_window(h).query_all_by_label(label).next().is_some()
}

/// Set the check "Fits <setup>".
fn fits(h: &mut H, on: bool) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.fits = on;
    }
    h.run_steps(3);
}

fn quiet(h: &H) {
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "the search queues no command");
}

#[test]
fn the_search_holds_between_the_pages() {
    let mut h = open_on(ToolSource::Catalog);
    search(&mut h, "ball");
    super::tool_library_editor::click_window_button(&mut h, "This document");
    assert_eq!(h.state().state.tool_search, "ball", "one search for the pages");
    assert_eq!(h.state().state.tool_library.as_ref().map(|v| v.source), Some(ToolSource::Document));
    quiet(&h);
}

#[test]
fn catalog_search_by_one_term_two_terms_a_diameter_no_match_and_esc() {
    let mut h = open_on(ToolSource::Catalog);
    let total = h.state_mut().state.tool_hits(ToolSource::Catalog, "").rows.len();
    fits(&mut h, false);
    assert!(has(&h, &format!("{total} tools")), "the count shows all {total} tools");
    search(&mut h, "ball");
    assert!(has(&h, "BN-0600") && has(&h, "BN-1000") && !has(&h, "EM-0600-4FL"), "one term: the type");
    search(&mut h, "6 ball");
    assert!(has(&h, "BN-0600") && !has(&h, "BN-1000") && !has(&h, "EM-0600-4FL"), "two terms combine");
    search(&mut h, "6 mm ball");
    assert!(has(&h, "BN-0600") && !has(&h, "BN-1000"), "a size with its unit, as it is said");
    search(&mut h, "Ø10");
    assert!(has(&h, "BN-1000") && !has(&h, "BN-0600"), "a diameter");
    search(&mut h, "no such tool");
    assert!(has(&h, NO_MATCH) && has(&h, &format!("0 of {total} tools")), "no match: the text and 0 of {total}");
    escape(&mut h);
    assert!(h.state().state.tool_search.is_empty(), "Esc clears the box");
    assert!(has(&h, &format!("{total} tools")));
    quiet(&h);
}

#[test]
fn document_search_by_name_type_diameter_part_number_no_match_and_esc() {
    let mut h = open_on(ToolSource::Document);
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    let mut tool = super::tool_library_editor::tool(&h, &name);
    // #898: a part number on the tool; the list reads it after the command.
    tool.catalog.part_number = Some("PN-4711-X".into());
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: name.clone(), tool: tool.clone() });
    h.run_steps(3);
    let u = h.state().state.units();
    let d = crate::egui_app::tool_library_dialog::shelf_rows::size(tool.diameter, u);
    let kind = crate::egui_app::browser_tree::kind_name(tool.kind);
    search(&mut h, &name.to_lowercase());
    assert!(has(&h, &name), "one term: the name");
    search(&mut h, &format!("{d} {kind}"));
    assert!(has(&h, &name), "two terms: the diameter {d} and the type {kind}");
    search(&mut h, "pn-4711");
    assert!(has(&h, &name), "the part number");
    search(&mut h, &format!("{name} 987.5"));
    assert!(has(&h, NO_MATCH) && !has(&h, &name), "a second term that does not match");
    escape(&mut h);
    assert!(has(&h, &name) && h.state().state.tool_search.is_empty(), "Esc clears the box");
    quiet(&h);
}

#[test]
fn my_library_search_by_name_two_terms_no_match_and_esc() {
    let mut h = open_on(ToolSource::Library);
    let lib = h.state_mut().state.component_library();
    let Some((name, kind)) = lib.all.first().map(|c| (c.component.name().to_owned(), components::kind_text(&c.component).to_lowercase())) else {
        panic!("the built-in component library is not empty");
    };
    let total = lib.all.len();
    assert!(has(&h, &components::count_text(total, total)), "the count shows all {total} components");
    let word = name.split_whitespace().next().unwrap_or_default().to_lowercase();
    search(&mut h, &word);
    assert!(has(&h, &name), "one term: the name");
    search(&mut h, &format!("{word} {kind}"));
    assert!(has(&h, &name), "two terms: the name and the kind");
    search(&mut h, "no such component");
    assert!(has(&h, &components::count_text(0, total)) && has(&h, "No component matches the filters."), "no match: 0 of {total}");
    escape(&mut h);
    assert!(has(&h, &name) && has(&h, &components::count_text(total, total)), "Esc clears the box");
    quiet(&h);
}

/// The three libraries alike: a new visit has no old search.
#[test]
fn a_new_visit_has_no_old_search() {
    let mut h = open_on(ToolSource::Document);
    search(&mut h, "no such tool");
    assert!(has(&h, NO_MATCH));
    h.state_mut().state.close_tool_library();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    assert!(h.state().state.tool_search.is_empty() && !has(&h, NO_MATCH));
}

#[test]
fn a_still_frame_builds_no_hits_and_a_change_builds_once() {
    let mut h = open_on(ToolSource::Document);
    h.run_steps(2);
    let b = h.state().state.tool_list.builds();
    h.run_steps(3);
    assert_eq!(h.state().state.tool_list.builds(), b, "a still frame reads and builds nothing");
    h.state_mut().state.tool_search = "zz".into();
    h.run_steps(3);
    let b1 = h.state().state.tool_list.builds();
    assert_eq!((b1.reads, b1.hits), (b.reads, b.hits + 1), "a new text builds the hits once, without a read");
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    let mut tool = super::tool_library_editor::tool(&h, &name);
    tool.diameter += 1.0;
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name, tool });
    h.run_steps(3);
    let b2 = h.state().state.tool_list.builds();
    assert!(b2.reads > b1.reads && b2.hits == b1.hits + 1, "a changed tool reads and builds once: {b1:?} -> {b2:?}");
    h.run_steps(3);
    assert_eq!(h.state().state.tool_list.builds(), b2, "and then holds");
}

/// #5960: the list is the SolidCraft kit's table; a click on the Name head
/// sorts the rows A to Z, a second Z to A, a third back to the listed
/// order. The order is view state: no command lands or queues.
#[test]
fn the_name_head_sorts_the_rows_and_lands_no_command() {
    let mut h = open_on(ToolSource::Document);
    let Some(seeded) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    // A second tool whose name sorts first.
    let tool = super::tool_library_editor::tool(&h, &seeded);
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "AA-sort".into(), tool });
    h.run_steps(3);
    let listed = h.state().state.tool_names();
    assert!(listed.len() >= 2, "the document has two tools: {listed:?}");
    let done = h.state().state.history.done_len();
    // One plain list: a group by machine would keep its own order.
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.by_machine = false;
    }
    h.run_steps(3);
    let order = |h: &H| -> Vec<String> {
        let mut at: Vec<(f32, String)> = listed
            .iter()
            .map(|n| {
                let top = library_window(h).query_all_by_role_and_label(Role::Button, n).next().map_or(f32::MAX, |node| node.rect().top());
                (top, n.clone())
            })
            .collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        at.into_iter().map(|(_, n)| n).collect()
    };
    let mut az = listed.clone();
    az.sort_by(|a, b| solidcraft_ui_kit::natural_cmp(a, b).then_with(|| a.cmp(b)));
    let za: Vec<String> = az.iter().rev().cloned().collect();
    let click_name = |h: &mut H| {
        let Some(head) = library_window(h).query_all_by_role_and_label(Role::Button, "Name").next() else {
            panic!("the Name head is a sort button");
        };
        head.click();
        h.run_steps(3);
    };
    let first = order(&h);
    click_name(&mut h);
    assert_eq!(order(&h), az, "one click: A to Z");
    click_name(&mut h);
    assert_eq!(order(&h), za, "two clicks: Z to A");
    click_name(&mut h);
    assert_eq!(order(&h), first, "three clicks: the listed order");
    assert_eq!(h.state().state.history.done_len(), done, "the sort lands no command");
    quiet(&h);
}

/// The row of tool `name`: the kit's row button.
fn row<'t>(h: &'t H, name: &'t str) -> egui_kittest::Node<'t> {
    library_window(h).query_all_by_role_and_label(Role::Button, name).next().unwrap_or_else(|| panic!("the list has the row {name}"))
}

/// The tool open in the window's editor, if any.
fn editing(h: &H) -> Option<String> {
    h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).map(|e| e.draft.name.clone())
}

/// Flow v2 slice 34a: the whole row reacts. A click selects the tool, a
/// double click and Enter on the selected row open it in the editor; that is
/// view state, so no command lands.
#[test]
fn a_click_selects_a_document_row_and_enter_or_a_double_click_opens_it() {
    // Short frames: two presses in 0.3 s are a double click.
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).with_step_dt(1.0 / 60.0).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    h.state_mut().state.open_tool_library();
    h.run_steps(4);
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    let done = h.state().state.history.done_len();
    let selected = |h: &H| h.state().state.tool_library.as_ref().and_then(|v| v.shelf.document.selected.clone());
    // The far end of the row, not its name.
    let at = row(&h, &name).rect();
    super::machines_pane::click_steps(&mut h, egui::pos2(at.right() - 6.0, at.center().y));
    assert_eq!((selected(&h).as_deref(), editing(&h)), (Some(name.as_str()), None), "a click anywhere on the row selects it");
    row(&h, &name).focus();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(editing(&h).as_deref(), Some(name.as_str()), "Enter on the selected row opens {name}");
    h.state_mut().state.close_tool_in_library();
    h.run_steps(60);
    let at = row(&h, &name).rect().center();
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
    assert_eq!(editing(&h).as_deref(), Some(name.as_str()), "a double click opens {name}");
    assert_eq!(h.state().state.history.done_len(), done, "opening the editor lands no command");
    quiet(&h);
}

/// #5960: the kit table's sideways area takes the vertical scroll target;
/// a row below the fold that takes the keyboard (as Tab gives it) still
/// scrolls into the list's view (`Table::reveal_row`).
#[test]
fn a_focused_row_below_the_fold_scrolls_into_view() {
    let mut h = open_on(ToolSource::Catalog);
    let view = h.state().state.tool_list.shelf.view();
    let Some(name) = view.groups.first().and_then(|g| g.rows.last()).map(|r| r.name.clone()) else {
        panic!("the library lists tools");
    };
    let win = library_window(&h).rect();
    let before = row(&h, &name).rect();
    assert!(!win.contains(before.center()), "the last row {name} starts below the fold: {before:?} in {win:?}");
    row(&h, &name).focus();
    h.run_steps(4);
    assert!(row(&h, &name).is_focused(), "the row has the keyboard");
    let after = row(&h, &name).rect();
    assert!(win.contains(after.center()), "the focused row {name} scrolled into view: {after:?} in {win:?}");
    quiet(&h);
}

/// #6537: the Catalog Add button holds a catalog speed above the mounted
/// machine's spindle maximum (10000 rpm here) to it, with the feed scaled,
/// and the status line says so.
#[test]
fn the_catalog_add_button_holds_the_speed_to_the_machine_and_says_so() {
    const TOOL: &str = "EM-0300-2FL";
    let catalog_rpm = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map_or(0.0, |(_, t)| t.rpm);
    assert!(catalog_rpm > 10000.0, "the catalog tool starts above the limit: {catalog_rpm}");
    let mut h = open_on(ToolSource::Catalog);
    h.state_mut().state.pending.push_back(crate::state::CommandKind::LoadBuiltinMachine("Tormach 770MX (ML)".into()));
    h.state_mut().state.tool_search = TOOL.to_owned();
    h.run_steps(3);
    row(&h, TOOL).click();
    h.run_steps(3);
    library_window(&h).get_by_role_and_label(Role::Button, crate::egui_app::tool_library_dialog::list::ADD).click();
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.status.contains("catalog speed 15000 rpm held to the") && !st.status.contains("will be held"), "{}", st.status);
    let tool = super::tool_library_editor::tool(&h, TOOL);
    assert_eq!((tool.rpm, tool.feed), (10000.0, 600.0));
}
