//! The actions of the tool library that leave the open operation page where it
//! is: each is a step of its own, and the edit of the page stays whole for its
//! own Apply, also when the document refuses it or it is still typed.
//! Gate map: covers ui::state_tool_use, ui::op_draft and
//! ui::egui_app::tool_library_dialog.
//! Provenance: our own tests over our own window; no HSMWorks material
//! involved.

use super::*;
use crate::egui_app::tool_library_dialog::{item_actions, list, remove_unused};
use crate::state::ToolSource;

/// The actions of the library that leave the page where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Beside {
    UseFor,
    UseProject,
    UseCopy,
    AddToDocument,
    AddCopy,
    Duplicate,
    Delete,
    RemoveUnused,
    NewTool,
    Import,
    Undo,
}

const BESIDE: [Beside; 11] = [
    Beside::UseFor,
    Beside::UseProject,
    Beside::UseCopy,
    Beside::AddToDocument,
    Beside::AddCopy,
    Beside::Duplicate,
    Beside::Delete,
    Beside::RemoveUnused,
    Beside::NewTool,
    Beside::Import,
    Beside::Undo,
];

fn click(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click_accesskit();
    h.run_steps(5);
}

fn menu(h: &mut H, entry: &str) {
    super::super::super::tool_library_editor::library_window(h).get_by_role_and_label(Role::ComboBox, item_actions::MORE).click_accesskit();
    h.run_steps(4);
    click(h, entry);
}

fn on(h: &mut H, source: ToolSource, tool: &str) {
    if let Some(v) = st(h).tool_library.as_mut() {
        v.source = source;
        let page = if source == ToolSource::Document { &mut v.shelf.document } else { &mut v.shelf.library };
        page.selected = Some(tool.to_owned());
        page.browse.open = Some((0..12).collect());
        page.browse.source = 0;
    }
    h.run_steps(3);
}

/// The document has a spare tool, and a different one under a shipped name.
fn before(h: &mut H) {
    for (name, d) in [("Spare", 8.0), ("EM-1000-4FL", 9.9)] {
        let mut tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("shipped").1;
        tool.diameter = d;
        st(h).pending.push_back(CommandKind::AddTool { name: name.into(), tool });
    }
    h.run_steps(3);
}

fn act(h: &mut H, what: Beside) {
    let to = matches!(what, Beside::UseFor | Beside::UseProject | Beside::UseCopy).then(|| ToolUse::Operation("Contour1".into()));
    match to {
        Some(to) => st(h).choose_tool_for(to),
        None => {
            st(h).open_tool_library();
            st(h).close_tool_in_library();
        }
    }
    h.run_steps(3);
    match what {
        Beside::UseFor => {
            on(h, ToolSource::Catalog, "EM-0800-4FL");
            click(h, "Use for Contour1");
        }
        Beside::UseProject | Beside::UseCopy => {
            on(h, ToolSource::Catalog, "EM-1000-4FL");
            click(h, "Use for Contour1");
            click(h, if what == Beside::UseProject { "Use project tool" } else { "Add library tool" });
        }
        Beside::AddToDocument => {
            on(h, ToolSource::Catalog, "EM-0800-4FL");
            click(h, list::ADD);
        }
        Beside::AddCopy => {
            on(h, ToolSource::Catalog, "EM-1000-4FL");
            click(h, list::ADD);
            click(h, "Add library tool");
        }
        Beside::Duplicate => {
            on(h, ToolSource::Document, "Spare");
            click(h, item_actions::DUPLICATE);
        }
        Beside::Delete => {
            on(h, ToolSource::Document, "Spare");
            menu(h, item_actions::REMOVE);
            click(h, "Delete Spare");
        }
        Beside::RemoveUnused => {
            menu(h, remove_unused::OPEN);
            click(h, &remove_unused::confirm(2));
        }
        Beside::NewTool => {
            crate::actions::begin_new_tool(st(h));
            h.run_steps(4);
            click(h, crate::egui_app::tool_library_dialog::frame::ADD_TOOL);
        }
        Beside::Import => {
            let dir = std::env::temp_dir().join(format!("camcraft-ui-beside-import-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("a folder");
            let file = camcraft_app::my_tools::library_path(&dir);
            let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").expect("shipped").1;
            camcraft_app::my_tools::add_tool("From a file", tool, &file).expect("written");
            st(h).import_tool_library_from(&file);
            h.run_steps(4);
            let _ = std::fs::remove_dir_all(&dir);
        }
        Beside::Undo => {
            run_cmd(Cmd::Undo, st(h));
            h.run_steps(5);
        }
    }
}

#[test]
fn each_other_action_of_the_library_is_a_step_beside_the_edit_of_the_page() {
    for e in EDITS {
        for what in BESIDE {
            let mut h = page();
            before(&mut h);
            let said = format!("{what:?} beside {e:?}");
            edit(&mut h, e);
            let (n, tools) = (done(&h), h.state().state.tool_names());
            act(&mut h, what);
            // The caret of the page ends before the action, or stays in its field.
            if h.state().state.op_page.typing {
                h.ctx.memory_mut(|m| m.focused().inspect(|f| m.surrender_focus(*f)));
                h.run_steps(3);
            }
            waits(&h, e, &said);
            let now = h.state().state.tool_names();
            let step = match what {
                Beside::UseProject => 0,
                Beside::Undo => -1,
                _ => 1,
            };
            assert_eq!(done(&h) as i64 - n as i64, step, "{said}: {}", status(&h));
            assert_eq!(now != tools, step != 0, "{said}: {}", status(&h));
            let drafted = h.state().state.op_ui.tool.clone();
            assert_eq!(drafted != "EM-0600-4FL", matches!(what, Beside::UseFor | Beside::UseProject | Beside::UseCopy), "{said}: the page has {drafted}");
            // The page's own Apply lands all of it, or says why it does not.
            st(&mut h).apply_operation_params("Contour1");
            h.run_steps(3);
            let op = params_of(&h, "Contour1");
            if e == Edit::Refused {
                assert!(depth(&op) > 0.0 && status(&h).contains("are not applied"), "{said}: {}", status(&h));
            } else {
                assert_eq!((contour_leave(&op), done(&h) as i64 - n as i64), (0.25, step + 1), "{said}: {}", status(&h));
            }
        }
    }
}
