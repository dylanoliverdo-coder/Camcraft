//! "Remove unused..." of the More menu (flow v2 2.3): the document's tools
//! that no operation and no table station uses. It names them and asks; the
//! confirm removes them as one undo step (`camcraft_app::tool_unused`). A tool
//! that is picked on an open operation page counts as used, also before that
//! page is applied.
//! Provenance: our own glue over the kit prompt; no HSMWorks material
//! involved.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::tool_unused;

use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::state::{ErrorScope, State};

/// The entry of the More menu.
pub(crate) const OPEN: &str = "Remove unused…";
/// Why the entry is shut.
pub(crate) const NONE: &str = "The job uses each tool of the document";
/// So many names stand in the question; the rest is a count.
const NAMED: usize = 8;

/// The tools that the entry removes.
pub(crate) fn names(state: &State) -> Vec<String> {
    let page = state.open_operation().is_some();
    let mut out = tool_unused::unused(&state.world);
    out.retain(|n| !(page && *n == state.op_ui.tool));
    out
}

/// Ask, when there is a tool to remove.
pub(super) fn ask(state: &mut State) {
    let names = names(state);
    if let Some(v) = state.tool_library.as_mut().filter(|_| !names.is_empty()) {
        v.shelf.unused = Some(names);
    }
}

fn tools(n: usize) -> String {
    if n == 1 { "1 tool".to_owned() } else { format!("{n} tools") }
}

/// The confirm's words.
pub(crate) fn confirm(n: usize) -> String {
    format!("Remove {}", tools(n))
}

/// The question: a kit prompt over the window.
pub(super) fn confirms(ctx: &egui::Context, state: &mut State) {
    let Some(asked) = state.tool_library.as_ref().and_then(|v| v.shelf.unused.clone()) else { return };
    let ok = confirm(asked.len());
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::ToolLibraryToolDelete);
    let answer = kit_prompt::ask(ctx, Id::unique("tool-library-unused-prompt"), ("delete", "Remove unused tools", Tone::Danger), &labels, keys, |ui| {
        let mut list = asked.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
        if asked.len() > NAMED {
            list = format!("{list} and {} more", asked.len() - NAMED);
        }
        kit_prompt::message(ui, format!("No operation uses {}: {list}. One undo brings them back.", tools(asked.len())));
    });
    let Some(answer) = answer else { return };
    if let Some(v) = state.tool_library.as_mut() {
        v.shelf.unused = None;
    }
    if answer != Action::Ok {
        return;
    }
    match tool_unused::remove(&state.world, &asked) {
        Ok(batch) => {
            state.execute_edit(batch);
            let done = format!("Removed {}", tools(asked.len()));
            *state.status = done.clone();
            if let Some(v) = state.tool_library.as_mut() {
                v.shelf.note = Some(done);
            }
        }
        Err(err) => state.refuse(ErrorScope::Tool, err.to_string()),
    }
}
