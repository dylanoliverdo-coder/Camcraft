//! The edits of the open tool editor at the doors of the document: Save, Post,
//! a generation, New, another tab, Close and Quit read or leave the document
//! with the edits in it, or they do not run.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own tests over our own command queue and project file; no
//! HSMWorks material involved.

use super::super::tool_library_assembly::{holder, pick, reference, window};
use super::super::tool_library_editor::{H, click_window_button, draft, library_window, tool, two_tools};
use super::super::*;
use super::{TOOL, open_tool};
use crate::egui_app::tool_library_dialog::frame::{APPLY, BACK};
use crate::state::{CommandKind, ErrorScope};

// The doors that close or leave a document, also one in another tab.
#[path = "tool_library_door_close.rs"]
mod close;

fn file(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-tool-door-{tag}-{}.camproj", std::process::id()))
}

/// The diameter of the tool in a saved project, read as Open reads it.
fn diameter_in(path: &std::path::Path) -> Option<f64> {
    let mut st = crate::state::State::new();
    st.run(CommandKind::OpenProjectFile(path.to_path_buf()));
    model::find_by_name(&st.world, TOOL).and_then(|e| model::tool_of(&st.world, &e)).map(|t| t.diameter)
}

fn status(h: &H) -> String {
    h.state().state.status.to_string()
}

/// The commands that read the document or leave it, each with a typed 6.125 mm.
fn doors(tag: &str) -> Vec<(&'static str, CommandKind)> {
    vec![
        ("Save", CommandKind::SaveProjectFile(file(&format!("{tag}-save")))),
        ("Post", CommandKind::PostProgramFile(file(&format!("{tag}-post")))),
        ("Setup sheet", CommandKind::SetupSheetFile(file(&format!("{tag}-sheet")))),
        ("Generate", CommandKind::GenerateOperation("Contour1".into())),
        ("Regenerate", CommandKind::RegenerateAll),
        ("Regenerate one setup", CommandKind::RegenerateSetup(None)),
        ("New", CommandKind::NewDocument),
        ("Quit", CommandKind::Quit),
    ]
}

#[test]
fn each_door_gets_the_typed_edit_first() {
    for (name, door) in doors("in") {
        let mut h = window();
        h.state_mut().state.history.mark_clean();
        let here = h.state().state.document_id();
        draft(&mut h).diameter = 6.125;
        h.run_steps(2);
        h.state_mut().state.pending.push_back(door);
        h.run_steps(3);
        assert!(!h.state().state.request_quit, "{name}: a changed document asks before it goes");
        crate::actions::activate_document(&mut h.state_mut().state, here);
        h.run_steps(2);
        assert_eq!(tool(&h, TOOL).diameter, 6.125, "{name}: {}", status(&h));
    }
    assert_eq!(diameter_in(&file("in-save")), Some(6.125), "the file has the edit");
    for tag in ["in-save", "in-post", "in-sheet"] {
        let _ = std::fs::remove_file(file(tag));
    }
}

/// A refused edit keeps the document, the editor and the typed number, and the
/// command does not run.
#[test]
fn a_refused_edit_stops_each_door() {
    for (name, door) in doors("no") {
        let mut h = window();
        h.state_mut().state.history.mark_clean();
        let here = h.state().state.document_id();
        draft(&mut h).diameter = 0.0;
        h.run_steps(2);
        h.state_mut().state.pending.push_back(door);
        h.run_steps(3);
        let st = &h.state().state;
        assert!(!st.request_quit && st.document_id() == here && st.unsaved_prompt.is_none(), "{name}");
        assert_eq!((open_tool(&h).as_deref(), draft(&mut h).diameter), (Some(TOOL), 0.0), "{name}: the editor stays");
        let why = h.state().state.error_for(ErrorScope::Tool).unwrap_or_default().to_owned();
        assert!(why.starts_with("not ") || why.starts_with("the document stays open"), "{name}: {why}");
        assert!(why.contains("diameter 0"), "{name}: the reason: {why}");
    }
    assert!(!file("no-save").exists() && !file("no-post").exists(), "nothing was written");
}

/// The holder goes with it: 20 mm shorter, saved from the editor.
#[test]
fn a_door_lands_the_stick_out_with_the_length() {
    let mut h = window();
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    draft(&mut h).shank_len -= 20.0;
    h.state_mut().state.pending.push_back(CommandKind::RegenerateAll);
    h.run_steps(3);
    assert_eq!(reference(&h, TOOL).map(|r| r.projection), Some(35.0), "{}", status(&h));
    assert_eq!(holder(&mut h).projection, 35.0);
}

/// A number that is still typed in its field: the door waits for it.
#[test]
fn a_door_waits_for_a_number_that_is_still_typed() {
    let mut h = window();
    let field = {
        let win = library_window(&h);
        let row = win.get_by_role_and_label(egui::accesskit::Role::Label, "Diameter").rect();
        win.query_all_by_role(egui::accesskit::Role::SpinButton).map(|n| n.rect()).find(|r| (r.center().y - row.center().y).abs() < 6.0).expect("the field")
    };
    h.drag_at(field.center());
    h.drop_at(field.center());
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(egui::Event::Text("6.5".into()));
    h.run_steps(2);
    assert_ne!(draft(&mut h).diameter, 6.5, "the number is in the field only");
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(file("typed")));
    h.run_steps(4);
    assert_eq!(tool(&h, TOOL).diameter, 6.5, "{}", status(&h));
    assert_eq!(diameter_in(&file("typed")), Some(6.5));
    let _ = std::fs::remove_file(file("typed"));
}

/// A new tool that was typed in is not in the document: Quit and Close stay,
/// also from another tab; Save writes the document as the page says it is.
#[test]
fn a_typed_new_tool_stops_quit_and_close() {
    let mut h = window();
    click_window_button(&mut h, BACK);
    h.state_mut().state.history.mark_clean();
    crate::actions::begin_new_tool(&mut h.state_mut().state);
    h.run_steps(3);
    let here = h.state().state.document_id();
    draft(&mut h).diameter = 6.125;
    h.run_steps(2);
    for door in [CommandKind::Quit, CommandKind::CloseDocument(here)] {
        h.state_mut().state.pending.push_back(door);
        h.run_steps(2);
        assert!(!h.state().state.request_quit && h.state().state.library_draft_is_new(), "{}", status(&h));
        assert!(status(&h).contains("Add tool or Cancel first"), "{}", status(&h));
    }
    crate::actions::new_document(&mut h.state_mut().state);
    h.run_steps(3);
    assert_ne!(h.state().state.document_id(), here);
    crate::actions::quit(&mut h.state_mut().state);
    h.run_steps(2);
    assert!(!h.state().state.request_quit && status(&h).contains("a new tool in"), "{}", status(&h));
    crate::actions::activate_document(&mut h.state_mut().state, here);
    h.run_steps(3);
    assert_eq!(draft(&mut h).diameter, 6.125, "the tab kept it");
}

/// A new tool that nobody touched is no edit: Quit goes.
#[test]
fn an_untouched_new_tool_stops_nothing() {
    let mut h = window();
    click_window_button(&mut h, BACK);
    h.state_mut().state.history.mark_clean();
    crate::actions::begin_new_tool(&mut h.state_mut().state);
    h.run_steps(3);
    crate::actions::quit(&mut h.state_mut().state);
    h.run_steps(2);
    assert!(h.state().state.request_quit, "{}", status(&h));
}

/// Another command renames the open tool: the typed numbers stay under the new
/// name. One that deletes it takes them along, and the status line says so.
#[test]
fn a_rename_keeps_the_edits_and_a_delete_names_them() {
    let mut h = window();
    draft(&mut h).diameter = 6.125;
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::RenameTool { from: TOOL.into(), to: "Agent".into() });
    h.run_steps(3);
    assert_eq!((open_tool(&h).as_deref(), draft(&mut h).diameter), (Some("Agent"), 6.125), "{}", status(&h));
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert_eq!(tool(&h, "Agent").diameter, 6.125, "{}", status(&h));

    let mut h = window();
    let (a, b) = two_tools(&mut h);
    let other = if a == TOOL { b } else { a };
    h.state_mut().state.open_tool_in_library(&other);
    h.run_steps(2);
    draft(&mut h).diameter += 0.125;
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::DeleteTool(other.clone()));
    h.run_steps(3);
    assert_eq!(open_tool(&h), None);
    assert!(status(&h).contains(&format!("{other} is gone, and its unapplied edits in the tool form went with it")), "{}", status(&h));
}

/// One click goes out with a typed name: to the list, out of the window, to
/// another tool.
#[test]
fn a_typed_name_goes_out_with_one_click() {
    for way in ["list", "cross", "tool"] {
        let mut h = window();
        let (a, b) = two_tools(&mut h);
        let other = if a == TOOL { b } else { a };
        h.state_mut().state.open_tool_in_library(TOOL);
        h.run_steps(2);
        h.state_mut().state.set_library_name_text(TOOL, "Renamed".into());
        draft(&mut h).diameter = 6.125;
        h.run_steps(2);
        match way {
            "list" => click_window_button(&mut h, BACK),
            "cross" => super::close_window(&mut h),
            _ => crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, &other, None),
        }
        h.run_steps(3);
        assert_eq!(tool(&h, "Renamed").diameter, 6.125, "{way}: {}", status(&h));
        let open = open_tool(&h);
        match way {
            "list" => assert!(open.is_none() && h.state().state.tool_library.is_some()),
            "cross" => assert!(h.state().state.tool_library.is_none()),
            _ => assert_eq!(open.as_deref(), Some(other.as_str())),
        }
    }
}

/// Looking at an EDM wire writes nothing, also when a file gave it another
/// shank; a typed diameter takes the shank along.
#[test]
fn a_look_at_a_wire_writes_nothing() {
    let mut h = window();
    let (name, wire) = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Wire).expect("a wire");
    let odd = camcraft_app::tools::Tool { shank_d: wire.diameter + 0.1, ..wire };
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: name.into(), tool: odd.clone() });
    h.run_steps(3);
    h.state_mut().state.open_tool_in_library(name);
    h.run_steps(4);
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((h.state().state.history.done_len(), tool(&h, name).shank_d), (done, odd.shank_d), "{}", status(&h));
}

/// The Issues row of a refused Apply goes when the next one lands.
#[test]
fn the_row_of_a_refusal_goes_when_the_edit_lands() {
    use super::super::tool_library_assembly::reasons::row_has;
    let mut h = window();
    pick(&mut h, "BT30 Weldon 12 mm");
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert!(row_has(&h, "does not fit"), "{}", status(&h));
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert_eq!(reference(&h, TOOL).map(|r| r.entry), Some("BT30 ER20".to_owned()));
    assert!(!row_has(&h, "does not fit") && h.state().state.error_for(ErrorScope::Tool).is_none());
}

/// The window keeps one scroll place, not one for each tool that was open, and
/// another tool starts at the top.
#[test]
fn the_scroll_of_the_page_is_one_entry() {
    let mut h = window();
    let (a, b) = two_tools(&mut h);
    let count = |h: &H| h.ctx.memory(|m| m.data.count::<egui::containers::scroll_area::State>());
    for name in [&a, &b, &a, &b] {
        h.state_mut().state.open_tool_in_library(name);
        h.run_steps(3);
    }
    let one = count(&h);
    for i in 0..6 {
        let name = format!("Many {i}");
        let of = tool(&h, TOOL);
        h.state_mut().state.pending.push_back(CommandKind::AddTool { name: name.clone(), tool: of });
        h.run_steps(2);
        h.state_mut().state.open_tool_in_library(&name);
        h.run_steps(3);
    }
    assert_eq!(count(&h), one, "six more tools add no entry");
}
