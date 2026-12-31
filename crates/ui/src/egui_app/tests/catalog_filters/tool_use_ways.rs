//! #7636: "Choose from library" is a way out of the tool editor as each other
//! one is: an edit is applied first, a refused edit or a holder draft keeps the
//! window. A tool of the user's own library goes in whole.
//! Gate map: covers ui::state_tool_use, ui::egui_app::tool_library_dialog.
//! Provenance: our own tests over our own window; no HSMWorks material
//! involved.

use camcraft_app::{my_tools as store, tool_body};

use super::super::super::tool_library_editor::{draft, open_in_window, tool};
use super::super::super::tool_library_mockup::{HOLDER, seeded_in_holder};
use super::*;
use crate::state::ComponentAction;

const TOOL: &str = "EM-0600-4FL";

fn target(h: &H) -> Option<ToolUse> {
    h.state().state.tool_library.as_ref().and_then(|v| v.target.clone())
}

fn ask(h: &mut H) {
    h.state_mut().state.choose_tool_for(ToolUse::Operation("Contour1".into()));
    h.run_steps(4);
}

/// The page of the operation, and the editor open on its tool.
fn editor() -> H {
    let mut h = shell_harness();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    open_in_window(&mut h, TOOL);
    h
}

#[test]
fn an_edit_of_the_open_tool_lands_before_the_library_opens_for_the_operation() {
    let mut h = editor();
    let done = h.state().state.history.done_len();
    draft(&mut h).diameter = 5.5;
    ask(&mut h);
    assert_eq!((tool(&h, TOOL).diameter, h.state().state.history.done_len()), (5.5, done + 1), "{}", h.state().state.status);
    assert_eq!(target(&h), Some(ToolUse::Operation("Contour1".into())));
}

#[test]
fn a_refused_edit_keeps_the_editor_and_says_why() {
    let mut h = editor();
    draft(&mut h).diameter = 0.0;
    ask(&mut h);
    assert_eq!((target(&h), draft(&mut h).diameter), (None, 0.0), "the editor stays with the typed number");
    let why = h.state().state.error_for(crate::state::ErrorScope::Tool).unwrap_or_default().to_owned();
    assert!(why.contains("diameter 0"), "{why}");
}

#[test]
fn a_holder_draft_keeps_its_form() {
    let mut h = editor();
    let id = format!("{}holder:BT30 ER20", camcraft_app::component_library::BUILTIN_PREFIX);
    h.state_mut().state.queue_component(ComponentAction::CopyAsUser { id });
    h.run_steps(4);
    let form = |h: &mut H| h.state_mut().state.tool_library.as_mut().and_then(|v| v.component_edit.as_mut()).map(|d| std::mem::replace(&mut d.name, "Mine".into()));
    assert!(form(&mut h).is_some(), "the form of the copy is open: {}", h.state().state.status);
    ask(&mut h);
    assert_eq!((target(&h), form(&mut h).as_deref()), (None, Some("Mine")), "the draft stays: {}", h.state().state.status);
}

/// The holder of an own tool comes along: into a document that has no such
/// tool, and as a copy under a free name beside another tool of its name.
#[test]
fn an_own_tool_goes_in_with_its_holder_also_beside_another_tool_of_its_name() {
    for taken in [false, true] {
        let dir = std::env::temp_dir().join(format!("camcraft-ui-tool-use-{taken}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut h = shell_harness();
        h.run_steps(2);
        let name = seeded_in_holder(&mut h);
        {
            let st = &mut h.state_mut().state;
            store::add_from(&st.world, &name, &store::library_path(&dir)).expect("written");
            st.tool_list.mine.dir = Some(Some(dir.clone()));
            st.pending.push_back(CommandKind::DeleteTool(name.clone()));
            if taken {
                let bare = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("shipped").1;
                st.pending.push_back(CommandKind::AddCatalogTool { name: name.clone(), tool: bare });
            }
        }
        h.run_steps(4);
        let mut h = choose_on_the_page(h);
        select(&mut h, &format!("mine:{name}"));
        press(&mut h, "Use for Contour1");
        if taken {
            press(&mut h, "Add library tool");
        }
        let st = &h.state().state;
        assert_eq!(st.op_ui.tool != name, taken, "{}: {}", st.op_ui.tool, st.status);
        let holder = |n: &str| model::find_by_name(&st.world, n).and_then(|e| tool_body::body_of(&st.world, &e)).and_then(|b| b.library).map(|r| r.entry);
        assert_eq!(holder(&st.op_ui.tool).as_deref(), Some(HOLDER), "taken {taken}: the holder of the own tool");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
