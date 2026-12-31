//! Flow v2 slice 35: "My tools" in the tool library window: the user's own
//! library file (`app::my_tools`) as rows of the Library page, and what the
//! window does with it. "Add to document" imports a tool with its holder and
//! its stack (one undo step). "Duplicate" on the Library page, "Save to My
//! tools" on the document's page and "Remove..." are edits of the file: they
//! queue no command and change no document. A tool that is added is starred.
//! Frame cost: the file is read when the window opens, after an edit of it
//! and by Refresh, never on a still frame.
//! Provenance: our own glue over our own store; no HSMWorks material
//! involved.

use std::path::PathBuf;
use std::rc::Rc;

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::commands::{ImportMode, ImportTools};
use camcraft_app::my_tools as store;
use camcraft_app::tool_library::LibraryTool;

use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::state::{ErrorScope, State, ToolRow};

/// The user's tools as last read.
#[derive(Default)]
pub struct Mine {
    /// The user tools folder: `None` = not resolved yet; `Some(None)` = there
    /// is none. A test points it at a temp folder.
    pub dir: Option<Option<PathBuf>>,
    read: Option<Rc<Vec<LibraryTool>>>,
    /// Why the file did not read; the shipped tools still show.
    pub error: Option<String>,
    /// The file that was read.
    pub file: Option<PathBuf>,
}

impl Mine {
    /// The library file, if there is a folder for it.
    fn path(&mut self) -> Option<PathBuf> {
        // A test reads no folder of the person who runs it.
        let dir = self.dir.get_or_insert_with(|| if cfg!(test) { None } else { store::user_dir() });
        dir.as_deref().map(store::library_path)
    }

    /// The saved geometry behind a row already loaded for the card.
    pub(super) fn saved(&self, name: &str) -> Option<&LibraryTool> {
        self.read.as_ref()?.iter().find(|t| t.name == name)
    }

    /// The tools, read once.
    pub(super) fn tools(&mut self) -> Rc<Vec<LibraryTool>> {
        if let Some(t) = &self.read {
            return Rc::clone(t);
        }
        self.file = self.path();
        let done = self.file.as_deref().map_or_else(|| Ok(Vec::new()), store::load);
        let (tools, error) = match done {
            Ok(t) => (t, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        self.error = error;
        let tools = Rc::new(tools);
        self.read = Some(Rc::clone(&tools));
        tools
    }
}

/// The id of a tool in the favourites: the library that holds it, and its name.
#[must_use]
pub(crate) fn star_id(name: &str, mine: bool) -> String {
    format!("{}:{name}", if mine { "mine" } else { "shipped" })
}

/// Star or unstar a tool of the Library page: a line of the preferences, not
/// a command.
pub(super) fn toggle(state: &mut State, id: &str) {
    state.session_prefs.library.toggle_tool(id);
    state.persist_prefs();
}

impl State {
    /// Read the user's tools again: the list and its rows follow.
    pub(crate) fn reload_my_tools(&mut self) {
        self.tool_list.mine.read = None;
        self.tool_list.read_at = None;
    }

    /// "Add to document" for a tool of the user: the import that a library
    /// file takes, with its holder, on a free number. One undo step. The line
    /// says what is not as it was saved (`store::for_document`).
    pub(crate) fn add_my_tool(&mut self, name: &str) {
        let tool = self.tool_list.mine.tools().iter().find(|t| t.name == name).cloned();
        match tool {
            Some(tool) => self.land_own_tool(tool),
            None => self.refuse(ErrorScope::Tool, format!("tool not added: My tools holds no tool '{name}'")),
        }
    }

    /// `tool` of the user's library into the document, also under the free name
    /// that a comparison gave it.
    pub(crate) fn land_own_tool(&mut self, tool: LibraryTool) {
        let planned = store::for_document(&self.world, tool)
            .and_then(|(t, notes)| Ok((ImportTools::with_number_options(&self.world, vec![t], ImportMode::Add, true, false, true).map_err(|e| e.to_string())?, notes)));
        match planned {
            Ok((command, notes)) => {
                let summary = std::iter::once(command.report().summary()).chain(notes).collect::<Vec<_>>().join(" - ");
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = summary;
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("tool not added: {err}")),
        }
    }
}

/// Why the file actions wait, if they do.
pub(super) fn no_folder(state: &mut State) -> Option<&'static str> {
    state.tool_list.mine.path().is_none().then_some("There is no folder for your own tools here")
}

/// A copy of `row` in My tools, starred: a tool of the document with all that
/// the document states of it, a shipped tool as it is.
pub(super) fn copy(state: &mut State, row: &ToolRow, of_document: bool) {
    let Some(path) = state.tool_list.mine.path() else { return };
    let done = if of_document {
        store::add_from(&state.world, &row.name, &path)
    } else if row.mine {
        copy_mine(state, &row.name, &path)
    } else {
        store::add_tool(&row.name, row.tool.clone(), &path)
    };
    let note = match done {
        Ok(name) => {
            if state.session_prefs.library.star_tool(&star_id(&name, true)) {
                state.persist_prefs();
            }
            state.reload_my_tools();
            if !of_document {
                show(state, &name);
            }
            format!("{name} is in My tools")
        }
        Err(why) => format!("Not saved: {why}"),
    };
    say(state, note);
}

fn copy_mine(state: &mut State, name: &str, path: &std::path::Path) -> Result<String, String> {
    let tool = state.tool_list.mine.tools().iter().find(|t| t.name == name).cloned().ok_or_else(|| format!("My tools holds no tool '{name}'"))?;
    store::add(tool, path)
}

/// Select the user's tool `name` on the Library page, with its group open.
fn show(state: &mut State, name: &str) {
    let tools = state.tool_list.mine.tools();
    let slot = tools.iter().find(|t| t.name == name).map(|t| super::categories::slot_of(t.tool.kind));
    state.tool_search.clear();
    if let Some(v) = state.tool_library.as_mut() {
        let id = star_id(name, true);
        v.shelf.library.browse.show_all();
        if let Some(slot) = slot {
            v.shelf.library.browse.set_open(slot, true);
        }
        v.shelf.library.reveal = Some(id.clone());
        v.shelf.library.selected = Some(id);
    }
}

fn say(state: &mut State, note: String) {
    if let Some(v) = state.tool_library.as_mut() {
        v.shelf.note = Some(note);
    }
}

/// The Remove question: a kit prompt over the window.
pub(super) fn confirms(ctx: &egui::Context, state: &mut State) {
    let Some(name) = state.tool_library.as_ref().and_then(|v| v.shelf.remove.clone()) else { return };
    let ok = kit_prompt::named("Remove", std::slice::from_ref(&name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    let answer = kit_prompt::ask(ctx, Id::unique("my-tools-remove-prompt"), ("delete", "Remove from My tools", Tone::Danger), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Remove '{name}' from My tools? This edits your library file and cannot be undone. A document that has the tool keeps its copy."));
    });
    let Some(answer) = answer else { return };
    if let Some(v) = state.tool_library.as_mut() {
        v.shelf.remove = None;
    }
    if answer != Action::Ok {
        return;
    }
    let Some(path) = state.tool_list.mine.path() else { return };
    let note = match store::remove(&path, &name) {
        Ok(()) => {
            let id = star_id(&name, true);
            if state.session_prefs.library.tool_is_favorite(&id) {
                toggle(state, &id);
            }
            state.reload_my_tools();
            format!("Removed {name}")
        }
        Err(why) => format!("Not removed: {why}"),
    };
    say(state, note);
}
