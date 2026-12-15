//! #6294: "Delete from My library" asks first. The button only names the row
//! (`ComponentsView::delete_ask`); this kit decision prompt (`kit_prompt`)
//! has a confirm that names the component, and only that
//! confirm queues the delete. Enter answers nothing; Cancel, Escape and the
//! close button drop only the question and keep the dialog (#6176).
//!
//! Provenance: our own glue over the kit prompt of the fixture library; no
//! vendor material.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use super::super::kit_prompt::{self, Labels, Prompt};
use crate::state::{ComponentAction, State};

/// Draw the prompt while a delete waits. A row that is gone, or that a
/// built-in now stands for, drops the question without a delete.
pub(super) fn show(ctx: &egui::Context, state: &mut State) {
    let Some(id) = state.tool_library.as_ref().and_then(|v| v.components.delete_ask.clone()) else {
        return;
    };
    let lib = state.component_library();
    let Some(name) = lib.all.iter().find(|c| c.component.id() == id && !c.is_builtin()).map(|c| c.component.name().to_owned()) else {
        drop_question(state);
        return;
    };
    let keys = kit_prompt::takes_keys(state, Prompt::ToolLibraryDelete);
    let ok = kit_prompt::named("Delete", std::slice::from_ref(&name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let answer = kit_prompt::ask(ctx, Id::unique("tool-library-delete-prompt"), ("delete", "Delete from My library", Tone::Danger), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Delete '{name}' from your library file? There is no undo: the file is not the document."));
    });
    match answer {
        Some(Action::Ok) => {
            drop_question(state);
            state.queue_component(ComponentAction::DeleteFromLibrary { id });
        }
        Some(_) => drop_question(state),
        None => {}
    }
}

fn drop_question(state: &mut State) {
    if let Some(v) = state.tool_library.as_mut() {
        v.components.delete_ask = None;
    }
}
