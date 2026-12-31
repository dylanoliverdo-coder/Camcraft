//! #7697: the tester's complaint - a "Project tools" section with a row per
//! tool ate the Browser's height with 15 or more tools - settled by taking
//! the rows out and leaving the tool library window as the tools' one door.
//! Since the owner's D2 fallback (22 Dec) the setup's Tools row lists the tools its operations use, not every tool; each setup keeps its
//! page, in its Tools group; the Library menu still opens
//! the window, and the window still opens, edits and deletes the same tool.
//! Gate map: covers ui::egui_app::browser_tree, ui::egui_app::browser_kit,
//! ui::egui_app::browser_pane, ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! browser row data; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::browser_kit;
use crate::egui_app::tool_library_dialog::frame::APPLY;
use crate::egui_app::tool_library_dialog::item_actions::REMOVE;

const TOOL: &str = "EM-0600-4FL";
const FIFTEEN: usize = 15;

/// The document with fifteen tools: the seed's and fourteen from the
/// catalog, added one undoable `AddTool` each.
fn fifteen_tools(h: &mut H) -> Vec<String> {
    for (name, tool) in camcraft_app::tools::catalog() {
        if h.state().state.tool_names().len() >= FIFTEEN {
            break;
        }
        let state = &h.state().state;
        if model::find_by_name(&state.world, name).is_some() || !crate::machine_modes::tool_kind_offered(&state.world, tool.kind) {
            continue;
        }
        h.state_mut().state.pending.push_back(CommandKind::AddTool { name: name.to_owned(), tool });
        h.run_steps(2);
    }
    let names = h.state().state.tool_names();
    assert_eq!(names.len(), FIFTEEN, "the document holds fifteen tools: {names:?}");
    names
}

/// A fifteen-tool project does not fill the Browser: under the setup's
/// Tools row (owner, 22 Dec: D2 fallback) stand only the tools its
/// operations use - here one - and the tip of the setup counts it.
#[test]
fn fifteen_tools_build_no_browser_row_per_tool() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (rows, leaves) = {
        let names = fifteen_tools(&mut h);
        let state = &h.state().state;
        let (rows, leaves) = panes::browser_rows(state);
        let used: Vec<&String> = names.iter().filter(|n| rows.iter().any(|row| row.label == **n)).collect();
        assert_eq!(used.len(), 1, "one row, for the one tool in use, not one per tool: {used:?}");
        (rows, leaves)
    };
    let keys = browser_kit::keys(&rows, &leaves);
    assert!(
        keys.iter().filter(|k| k.contains("tool:")).count() == 1,
        "one kit row stands for a tool: {:?}",
        keys.iter().filter(|k| k.contains("tool")).collect::<Vec<_>>()
    );
    let setup = rows.first().expect("the setup's row");
    assert!(setup.suffix.lines().any(|l| l == "1 tool"), "its tip counts the tools its operations use: {}", setup.suffix);
    assert!(!rows.iter().any(|row| row.label == "Project tools"), "no project tools section");
}

/// The tools' one door: the Library menu's "Tools…" opens the window,
/// the window opens the tool, edits it (Apply) and deletes it after a named
/// confirm - every access the Browser's row gave before #7697.
#[test]
fn the_window_is_the_one_door_to_open_edit_and_delete() {
    let mut h = shell_harness();
    h.run_steps(2);
    let names = fifteen_tools(&mut h);
    let tool = names.iter().find(|name| name.as_str() != TOOL).expect("an unused tool").as_str();

    // The door from the Library menu of the bar.
    h.get_by_label("Library menu").click();
    h.run_steps(3);
    h.get_by_label("Tools…").click();
    h.run_steps(3);
    assert!(h.state().state.tool_library.is_some(), "the Library menu opens the tool library window");

    // Open: the row's click's access.
    h.state_mut().state.open_tool_in_library(tool);
    h.run_steps(3);
    let opened = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    assert_eq!(opened.as_deref(), Some(tool), "the window opens the tool in its editor");
    let editable = {
        let window = library_window(&h);
        window.query_by_role_and_label(Role::Button, APPLY).is_some()
    };
    assert!(editable, "the editor's Apply is the edit door");
    assert!(
        h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).map(|e| e.draft.name.as_str()) == Some(tool),
        "the editor's draft is the tool's, ready to edit"
    );

    // Delete: the door Properties' page had, now in the window.
    super::tool_library_editor::click_window_button(&mut h, REMOVE);
    let confirm = format!("Delete {tool}");
    assert!(h.query_by_label(&confirm).is_some(), "the delete asks first, naming the tool");
    assert!(model::find_by_name(&h.state().state.world, tool).is_some(), "one click deletes nothing");
    h.get_by_label(&confirm).click();
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, tool).is_none(), "the confirm deletes the tool");
}
