//! Review of #8822 (#8275): no way out of the tool library drops an edit that
//! is not applied without a word. One table: from the open editor, from the
//! Holders page over it and from the form of a holder over it, each way out,
//! with typed numbers and with a picked holder. After each the edit stands in
//! the editor, or it is in the document as one undo step.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use super::super::tool_library_assembly::{holder, pick, reference, window};
use super::super::tool_library_editor::{H, click_window_button, draft, library_window, tool, two_tools};
use super::super::*;
use super::TOOL;
use crate::egui_app::tool_library_dialog::frame::{APPLY, BACK, CLOSE, CLOSE_WINDOW, DUPLICATE, REVERT};
use crate::egui_app::tool_library_dialog::item_actions;
use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, PAGES, holder_shelf};
use crate::state::{CommandKind, ComponentDraft};

/// The number that the user typed and did not apply.
const TYPED: f64 = 6.125;
const PICK: &str = "BT30 ER20";

type Way = (&'static str, fn(&mut H));

fn esc(h: &mut H) {
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
}

/// The cross of the title row, and the Close of a list page's footer: a list
/// page has both under one name.
fn cross(h: &mut H) {
    close(h, CLOSE_WINDOW, |a, b| a < b);
}

fn footer_close(h: &mut H) {
    close(h, CLOSE, |a, b| a > b);
}

fn close(h: &mut H, label: &str, before: fn(f32, f32) -> bool) {
    let window = library_window(h);
    let found = window.query_all_by_role_and_label(egui::accesskit::Role::Button, label);
    let node = found.reduce(|a, b| if before(b.rect().top(), a.rect().top()) { b } else { a });
    node.unwrap_or_else(|| panic!("a button {label}")).click();
    h.run_steps(3);
}

fn other_tool(h: &H) -> String {
    h.state().state.tool_names().into_iter().find(|n| n != TOOL).unwrap_or_else(|| panic!("a second tool"))
}

fn ribbon(h: &mut H) {
    crate::egui_app::tests::view_menu::open_tools(h);
    h.run_steps(3);
}

fn undo(h: &mut H) {
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
}

fn redo(h: &mut H) {
    undo(h);
    crate::actions::redo(&mut h.state_mut().state);
    h.run_steps(3);
}

/// Another tool comes into the document: Import and the assistant do that.
fn tool_comes_in(h: &mut H) {
    let st = &h.state().state;
    let next = camcraft_app::tools::catalog().into_iter().find(|(n, t)| {
        model::find_by_name(&st.world, n).is_none() && crate::machine_modes::tool_kind_offered(&st.world, t.kind)
    });
    let (name, tool) = next.unwrap_or_else(|| panic!("the catalog has a third tool"));
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: name.to_owned(), tool });
    h.run_steps(3);
}

/// A new document opens beside this one, and the user comes back to it.
fn new_document_and_back(h: &mut H) {
    let here = h.state().state.document_id();
    crate::actions::new_document(&mut h.state_mut().state);
    h.run_steps(3);
    assert_ne!(h.state().state.document_id(), here, "a new document opens beside this one");
    crate::actions::activate_document(&mut h.state_mut().state, here);
    h.run_steps(3);
}

fn from_properties(h: &mut H) {
    let other = other_tool(h);
    crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, &other, None);
    h.run_steps(3);
}

/// The ways out that each page of the window has.
const EACH_PAGE: [Way; 9] = [
    ("page This document", |h| click_window_button(h, PAGES[0])),
    ("page Library", |h| click_window_button(h, PAGES[1])),
    ("page Holders", |h| click_window_button(h, HOLDERS_PAGE)),
    ("the cross", cross),
    ("Esc", esc),
    ("the Tools button of the ribbon", ribbon),
    ("another tool from Properties", from_properties),
    ("a tool that comes in", tool_comes_in),
    ("a new document", new_document_and_back),
];

const HISTORY: [Way; 2] = [("undo of another command", undo), ("redo of another command", redo)];

const EDITOR: [Way; 3] = [
    ("List", |h| click_window_button(h, BACK)),
    ("Duplicate", |h| click_window_button(h, DUPLICATE)),
    ("Remove", |h| click_window_button(h, item_actions::REMOVE)),
];

const HOLDERS: [Way; 6] = [
    ("Close", footer_close),
    ("another holder", |h| {
        h.state_mut().state.open_holder_in_library(Some("BT40 ER32"));
        h.run_steps(3);
    }),
    ("New holder", |h| click_window_button(h, holder_shelf::NEW_HOLDER)),
    ("Duplicate a holder", |h| {
        h.state_mut().state.open_holder_in_library(Some("BT40 ER32"));
        h.run_steps(3);
        click_window_button(h, item_actions::DUPLICATE);
    }),
    ("Remove a holder", |h| {
        click_window_button(h, holder_shelf::NEW_HOLDER);
        click_window_button(h, BACK);
        let id = camcraft_app::tool_assembly::components(&h.state().state.world).last().map(|r| r.component.id().to_owned());
        let id = id.unwrap_or_else(|| panic!("the new holder"));
        h.state_mut().state.queue_component(crate::state::ComponentAction::DeleteFromDocument { id });
        h.run_steps(3);
    }),
    ("undo of a new holder", |h| {
        click_window_button(h, holder_shelf::NEW_HOLDER);
        undo(h);
    }),
];

const FORM: [Way; 1] = [("List", |h| click_window_button(h, BACK))];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edit {
    Numbers,
    Holder,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    Editor,
    Holders,
    Form,
}

/// The editor with `edit` in it, and the page `from` over it.
fn at(from: From, edit: Edit) -> H {
    let mut h = window();
    two_tools(&mut h);
    match edit {
        Edit::Numbers => draft(&mut h).diameter = TYPED,
        Edit::Holder => pick(&mut h, PICK),
    }
    h.run_steps(2);
    if from != From::Editor {
        // The tab would apply the edit; "Open holder" leaves it alone.
        h.state_mut().state.open_holder_in_library(None);
        h.run_steps(3);
    }
    if from == From::Form {
        click_window_button(&mut h, holder_shelf::NEW_HOLDER);
        assert!(form(&h).is_some(), "the form of the new holder is open");
    }
    assert!(stands(&mut h, edit), "{from:?}: the {edit:?} edit stands before the way out");
    h
}

fn form(h: &H) -> Option<&ComponentDraft> {
    h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref())
}

/// The question of Remove waits for its answer.
fn asks(h: &H) -> bool {
    h.state().state.tool_library.as_ref().is_some_and(|v| v.tool_delete_ask.is_some())
}

/// The way out wrote the edit to the document, and one undo takes it back.
fn landed(h: &mut H, edit: Edit) -> bool {
    let there = |h: &H| match edit {
        Edit::Numbers => tool(h, TOOL).diameter == TYPED,
        Edit::Holder => reference(h, TOOL).is_some_and(|r| r.entry == PICK),
    };
    there(h) && {
        undo(h);
        !there(h)
    }
}

/// The edit is in the editor of its tool, not applied.
fn stands(h: &mut H, edit: Edit) -> bool {
    let open = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()) == Some(TOOL);
    open && match edit {
        Edit::Numbers => draft(h).diameter == TYPED,
        Edit::Holder => holder(h).library.as_deref() == Some(PICK) && reference(h, TOOL).is_none(),
    }
}

fn walk(from: From, ways: impl Iterator<Item = &'static Way>) {
    let mut gone = Vec::new();
    for (name, way) in ways {
        for edit in [Edit::Numbers, Edit::Holder] {
            let mut h = at(from, edit);
            way(&mut h);
            if asks(&h) {
                esc(&mut h);
            }
            let status = h.state().state.status.to_string();
            if asks(&h) || !(stands(&mut h, edit) || landed(&mut h, edit)) {
                gone.push(format!("{name} with {edit:?} (status: {status})"));
            }
        }
    }
    assert!(gone.is_empty(), "from {from:?} the edit is gone after: {gone:#?}");
}

#[test]
fn no_way_out_of_the_editor_drops_an_edit_without_a_word() {
    walk(From::Editor, EACH_PAGE.iter().chain(&HISTORY).chain(&EDITOR));
}

#[test]
fn no_way_out_of_the_holders_page_drops_an_edit_without_a_word() {
    walk(From::Holders, EACH_PAGE.iter().chain(&HISTORY).chain(&HOLDERS));
}

#[test]
fn no_way_out_of_a_holder_form_drops_an_edit_without_a_word() {
    // The form shows no page tabs.
    walk(From::Form, EACH_PAGE.iter().filter(|(name, _)| !name.starts_with("page ")).chain(&FORM));
}

/// The form of a holder stays with its own edits, and says why; Revert opens
/// the way out.
#[test]
fn the_form_of_a_holder_stays_with_its_own_edits() {
    const NEW: &str = "Typed holder";
    let ways: [Way; 2] = [("List", |h| click_window_button(h, BACK)), ("the cross", cross)];
    for (name, way) in &ways {
        let mut h = shell_harness();
        h.run_steps(2);
        ribbon(&mut h);
        click_window_button(&mut h, HOLDERS_PAGE);
        click_window_button(&mut h, holder_shelf::NEW_HOLDER);
        if let Some(d) = h.state_mut().state.tool_library.as_mut().and_then(|v| v.component_edit.as_mut()) {
            d.name = NEW.to_owned();
        }
        h.run_steps(2);
        way(&mut h);
        assert_eq!(form(&h).map(|d| d.name.as_str()), Some(NEW), "{name}: the form stays");
        assert!(h.state().state.status.contains("Apply or Revert first"), "{name}: {}", *h.state().state.status);
        click_window_button(&mut h, REVERT);
        assert_ne!(form(&h).map(|d| d.name.as_str()), Some(NEW), "{name}: Revert drops the edit");
        way(&mut h);
        assert!(form(&h).is_none(), "{name}: then the form closes");
    }
}

/// A command that changes the open tool itself reads the form again. An edit
/// that goes with it is named in the status line; Apply is no such case.
#[test]
fn a_command_on_the_open_tool_names_the_edit_that_it_takes() {
    let mut h = at(From::Editor, Edit::Numbers);
    click_window_button(&mut h, APPLY);
    assert!(!h.state().state.status.contains("replaced its unapplied edits"), "Apply took the edit in: {}", *h.state().state.status);
    draft(&mut h).diameter = TYPED + 1.0;
    h.run_steps(2);
    undo(&mut h);
    assert!(draft(&mut h).diameter < TYPED, "the form follows the undo");
    let status = h.state().state.status.to_string();
    assert!(status.contains("EM-0600-4FL changed, which replaced its unapplied edits in the tool form"), "{status}");
}
