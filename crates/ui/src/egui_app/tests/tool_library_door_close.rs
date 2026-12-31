//! No door that closes or leaves a document drops an edit of the tool library
//! without a word: the × of a tab, its middle button, Quit, New and Open, and
//! a call from outside, on the active document and on one in another tab, with
//! each kind of edit. After each the edit stands in its editor, or it is in
//! the document that is still open.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state, ui::mcp_host.
//! Provenance: our own structural tests over our own tabs, command queue and
//! agent door; no HSMWorks material involved.

use camcraft_app::mcp::{Inbox, Request};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};

use super::super::super::tool_library_assembly::{holder, pick, reference, window};
use super::super::super::tool_library_editor::{H, click_window_button, draft, library_window, tool};
use super::super::super::*;
use super::super::{TOOL, open_tool};
use crate::egui_app::tool_library_dialog::frame::BACK;
use crate::egui_app::tool_library_dialog::holder_shelf;
use crate::state::{CommandKind, DocumentId};

const TYPED: f64 = 6.125;
const PICK: &str = "BT30 ER20";
const FORM: &str = "Typed holder";
const FILE: &str = "first.camproj";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edit {
    NewTool,
    Numbers,
    /// Numbers that Apply refuses.
    Refused,
    Holder,
    /// The form of a holder of the document.
    Form,
}

const EDITS: [Edit; 5] = [Edit::NewTool, Edit::Numbers, Edit::Refused, Edit::Holder, Edit::Form];

/// Two documents, both saved and clean. The first is active and has `edit`.
fn two_documents(edit: Edit) -> (H, DocumentId, DocumentId) {
    let mut h = window();
    h.state_mut().state.project_path = Some(FILE.into());
    let first = h.state().state.document_id();
    crate::actions::new_document(&mut h.state_mut().state);
    h.run_steps(3);
    let second = h.state().state.document_id();
    h.state_mut().state.history.mark_clean();
    crate::actions::activate_document(&mut h.state_mut().state, first);
    h.run_steps(3);
    assert!(second != first && h.state().state.document_id() == first, "two documents");
    make(&mut h, edit);
    (h, first, second)
}

fn make(h: &mut H, edit: Edit) {
    match edit {
        Edit::NewTool => {
            click_window_button(h, BACK);
            crate::actions::begin_new_tool(&mut h.state_mut().state);
            h.run_steps(3);
            draft(h).diameter = TYPED;
        }
        Edit::Numbers => draft(h).diameter = TYPED,
        Edit::Refused => draft(h).diameter = 0.0,
        Edit::Holder => pick(h, PICK),
        Edit::Form => {
            h.state_mut().state.open_holder_in_library(None);
            h.run_steps(3);
            click_window_button(h, holder_shelf::NEW_HOLDER);
            let form = h.state_mut().state.tool_library.as_mut().and_then(|v| v.component_edit.as_mut()).expect("the form of the holder");
            form.name = FORM.to_owned();
        }
    }
    h.run_steps(2);
    h.state_mut().state.history.mark_clean();
    h.run_steps(1);
    assert!(stands(h, edit), "{edit:?} stands before the door");
}

fn stands(h: &mut H, edit: Edit) -> bool {
    let open = open_tool(h);
    match edit {
        Edit::NewTool => h.state().state.library_draft_is_new() && draft(h).diameter == TYPED,
        Edit::Numbers => open.as_deref() == Some(TOOL) && draft(h).diameter == TYPED,
        Edit::Refused => open.as_deref() == Some(TOOL) && draft(h).diameter == 0.0,
        Edit::Holder => open.as_deref() == Some(TOOL) && holder(h).library.as_deref() == Some(PICK),
        Edit::Form => h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).is_some_and(|d| d.name == FORM),
    }
}

fn landed(h: &H, edit: Edit) -> bool {
    match edit {
        Edit::Numbers => tool(h, TOOL).diameter == TYPED,
        Edit::Holder => reference(h, TOOL).is_some_and(|r| r.entry == PICK),
        Edit::NewTool | Edit::Refused | Edit::Form => false,
    }
}

/// A call of an agent, through the inbox of the window.
fn call(h: &mut H, name: &str, id: DocumentId) -> Value {
    let (tx, inbox) = Inbox::channel();
    h.state_mut().state.mcp = Some(inbox);
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": { "id": id.value() } } });
    let (request, reply) = Request::pair(line.to_string());
    tx.send(request).expect("the inbox is open");
    h.run_steps(4);
    serde_json::from_str(&reply.try_recv().expect("the window answered").expect("a reply line")).expect("json")
}

fn click(h: &mut H, at: egui::Pos2, button: egui::PointerButton) {
    h.input_mut().events.push(Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(4);
}

/// The tab of the first document, whether it is marked as changed or not.
fn tab(h: &H) -> egui::Rect {
    h.query_all_by_role(Role::Tab).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(FILE))).expect("the tab of the first document").rect()
}

type Door = (&'static str, fn(&mut H, DocumentId));

/// The doors that take the first document away.
const DOORS: [Door; 4] = [
    ("the cross of the tab", |h, _| {
        let at = tab(h);
        click(h, egui::pos2(at.right() - 15.0, at.center().y), egui::PointerButton::Primary);
    }),
    ("the middle button on the tab", |h, _| {
        let at = tab(h);
        click(h, at.center(), egui::PointerButton::Middle);
    }),
    ("a close from outside", |h, id| drop(call(h, "close_document", id))),
    ("Quit", |h, _| {
        crate::actions::quit(&mut h.state_mut().state);
        h.run_steps(4);
    }),
];

/// What became of the edit; the first document is shown again to look at it.
fn after(h: &mut H, first: DocumentId, edit: Edit) -> &'static str {
    let st = &h.state().state;
    if st.request_quit {
        return "GONE: the program ends";
    }
    if !st.document_summaries().iter().any(|d| d.id == first) {
        return "GONE: the document is closed";
    }
    if h.state().state.document_id() != first {
        crate::actions::activate_document(&mut h.state_mut().state, first);
        h.run_steps(3);
    }
    match (landed(h, edit), stands(h, edit)) {
        (true, _) => "applied, the document is open",
        (_, true) => "kept, the document is open",
        _ => "GONE: the editor lost it",
    }
}

fn walk(other: bool) {
    let mut lines = Vec::new();
    for edit in EDITS {
        for (name, door) in &DOORS {
            let (mut h, first, second) = two_documents(edit);
            if other {
                // An agent goes to the other tab: the user left nothing.
                call(&mut h, "activate_document", second);
            }
            let at = h.state().state.document_id() == first;
            door(&mut h, first);
            let status = h.state().state.status.to_string();
            let quiet = h.state().state.unsaved_prompt.is_none() && status.is_empty();
            let end = after(&mut h, first, edit);
            lines.push(format!("{edit:?} | {name} | {} | {end}{} | {status}", if at { "active" } else { "other" }, if quiet { " NO WORD" } else { "" }));
        }
    }
    let table = lines.join("\n");
    println!("{table}");
    assert!(!table.contains("GONE") && !table.contains("NO WORD"), "\n{table}");
}

#[test]
fn no_door_of_the_active_document_drops_an_edit() {
    walk(false);
}

#[test]
fn no_door_of_a_document_in_another_tab_drops_an_edit() {
    walk(true);
}

/// "New tool" typed in the first document, then the other tab by a click, then
/// the first document is closed at its tab: it stays, it is shown, and it says
/// what to do.
#[test]
fn a_typed_new_tool_keeps_the_document_of_another_tab_open() {
    for (name, door) in &DOORS[..3] {
        let (mut h, first, second) = two_documents(Edit::NewTool);
        crate::actions::activate_document(&mut h.state_mut().state, second);
        h.run_steps(3);
        assert_eq!(h.state().state.document_id(), second, "{name}");
        door(&mut h, first);
        let st = &h.state().state;
        assert_eq!(st.document_count(), 2, "{name}: both documents are open: {}", *st.status);
        assert_eq!(st.document_id(), first, "{name}: the document that waits is shown");
        assert!(st.status.contains("Add tool or Cancel first"), "{name}: {}", *st.status);
        assert_eq!(draft(&mut h).diameter, TYPED, "{name}");
        // Cancel drops the draft, and then the same door closes the document.
        click_window_button(&mut h, crate::egui_app::tool_library_dialog::frame::CANCEL);
        door(&mut h, first);
        assert_eq!((h.state().state.document_count(), h.state().state.document_id()), (1, second), "{name}: {}", *h.state().state.status);
    }
}

/// An untouched new tool in another tab is no edit: the document closes.
#[test]
fn an_untouched_new_tool_in_another_tab_stops_no_door() {
    for (name, door) in &DOORS[..3] {
        let (mut h, first, second) = two_documents(Edit::NewTool);
        click_window_button(&mut h, crate::egui_app::tool_library_dialog::frame::CANCEL);
        crate::actions::begin_new_tool(&mut h.state_mut().state);
        h.run_steps(3);
        crate::actions::activate_document(&mut h.state_mut().state, second);
        h.run_steps(3);
        door(&mut h, first);
        assert_eq!((h.state().state.document_count(), h.state().state.document_id()), (1, second), "{name}: {}", *h.state().state.status);
    }
}

/// A number that is still typed in its field when the call from outside comes:
/// beside an open operation page, which waits for each typed number, and
/// without one, where the window of the tool library is the one that waits.
#[test]
fn a_call_from_outside_waits_for_a_number_that_is_still_typed() {
    for (name, page) in [("activate_document", true), ("close_document", true), ("activate_document", false), ("close_document", false)] {
        let (mut h, first, second) = two_documents(Edit::Numbers);
        if !page {
            crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode(String::new(), crate::state::SetupPage::Settings));
            h.run_steps(3);
        }
        let field = {
            let win = library_window(&h);
            let row = win.get_by_role_and_label(Role::Label, "Diameter").rect();
            win.query_all_by_role(Role::SpinButton).map(|n| n.rect()).find(|r| (r.center().y - row.center().y).abs() < 6.0).expect("the field")
        };
        h.drag_at(field.center());
        h.drop_at(field.center());
        h.run_steps(3);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(1);
        h.event(egui::Event::Text("6.5".into()));
        h.run_steps(2);
        assert_ne!(draft(&mut h).diameter, 6.5, "{name}: the number is in the field only");
        assert_eq!(h.state().state.op_page.typing, page, "{name}: who waits");
        let reply = call(&mut h, name, if name == "activate_document" { second } else { first });
        assert_eq!(reply["result"]["isError"], json!(false), "{name}: {reply}");
        if name == "activate_document" {
            assert_eq!(h.state().state.document_id(), second, "the call ran after the wait");
            crate::actions::activate_document(&mut h.state_mut().state, first);
            h.run_steps(3);
        } else {
            assert_eq!(reply["result"]["structuredContent"]["needs_user"], json!(true), "{name}: {reply}");
        }
        assert_eq!(tool(&h, TOOL).diameter, 6.5, "{name}, page {page}: {}", *h.state().state.status);
    }
}

/// New and Open over an untouched blank document take its place, in its tab.
/// The window of the tool library stays, and a new tool that was typed in it.
#[test]
fn new_and_open_over_a_blank_document_keep_a_typed_new_tool() {
    let path = std::env::temp_dir().join(format!("camcraft-tool-door-blank-{}.camproj", std::process::id()));
    let mut saved = window();
    saved.state_mut().state.run(CommandKind::SaveProjectFile(path.clone()));
    for door in [CommandKind::NewDocument, CommandKind::OpenProjectFile(path.clone())] {
        let name = format!("{door:?}").chars().take(12).collect::<String>();
        let mut h = Harness::builder().with_size(Vec2::new(1280.0, 900.0)).build_ui_state(frame, ShellUi::blank());
        h.run_steps(3);
        let first = h.state().state.document_id();
        crate::actions::begin_new_tool(&mut h.state_mut().state);
        h.run_steps(3);
        draft(&mut h).diameter = TYPED;
        h.run_steps(2);
        h.state_mut().state.pending.push_back(door);
        h.run_steps(4);
        assert_eq!((h.state().state.document_count(), h.state().state.document_id()), (1, first), "{name}: it took the place");
        assert!(stands(&mut h, Edit::NewTool), "{name}: {}", *h.state().state.status);
    }
    let _ = std::fs::remove_file(path);
}

/// A Quit that waits (for a post) goes on in a later frame. What was typed in
/// the meantime stops it, and Cancel of the draft does not start it again.
#[test]
fn a_quit_that_waited_does_not_end_over_a_later_edit() {
    for other in [false, true] {
        let (mut h, first, second) = two_documents(Edit::NewTool);
        if other {
            crate::actions::activate_document(&mut h.state_mut().state, second);
            h.run_steps(3);
        }
        h.state_mut().state.approve_current_document_quit();
        h.run_steps(3);
        assert!(!h.state().state.request_quit, "other {other}: the program ends");
        assert!(h.state().state.status.contains("Cancel"), "other {other}: {}", *h.state().state.status);
        if other {
            // No question of a Quit is open, so the other tab closes.
            crate::actions::close_document(&mut h.state_mut().state, second);
            h.run_steps(3);
            assert_eq!((h.state().state.document_count(), h.state().state.document_id()), (1, first), "{}", *h.state().state.status);
        }
        click_window_button(&mut h, crate::egui_app::tool_library_dialog::frame::CANCEL);
        assert!(!h.state().state.request_quit, "other {other}: the Quit is over");
    }
    let (mut h, first, _) = two_documents(Edit::Refused);
    h.state_mut().state.approve_current_document_quit();
    h.run_steps(3);
    assert!(!h.state().state.request_quit && stands(&mut h, Edit::Refused), "{}", *h.state().state.status);
    assert_eq!(h.state().state.document_id(), first);
}

/// The new tool waits under the Holders page: the door that stops for it shows
/// its page, where Add tool and Cancel are.
#[test]
fn a_door_that_stops_for_a_new_tool_shows_it() {
    let (mut h, first, second) = two_documents(Edit::NewTool);
    h.state_mut().state.open_holder_in_library(None);
    h.run_steps(3);
    let page = |h: &H| h.state().state.tool_library.as_ref().map(|v| v.page);
    assert_eq!(page(&h), Some(crate::state::LibraryPage::Holders));
    crate::actions::activate_document(&mut h.state_mut().state, second);
    h.run_steps(3);
    crate::actions::close_document(&mut h.state_mut().state, first);
    h.run_steps(3);
    assert_eq!((h.state().state.document_id(), page(&h)), (first, Some(crate::state::LibraryPage::Tools)), "{}", *h.state().state.status);
    assert!(library_window(&h).query_by_role_and_label(Role::Button, crate::egui_app::tool_library_dialog::frame::ADD_TOOL).is_some());
}
