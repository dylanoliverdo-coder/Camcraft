//! The Library menu of the bar (#9761): one row for each library that the
//! program has. A row opens the window that the library has today; the other
//! ways in (the Browser, the pages, the command search) stay. A library with
//! no window of its own (the thread library is a part of the Threading page)
//! has no row. Our own code; no vendor material.

use solidcraft_ui_kit::Item;

use crate::state::State;

use super::menu_rows::{Act, Rows};

/// The button of the menu, as the app bar names it.
pub(in crate::egui_app) const LIBRARY_MENU: &str = "Library menu";
/// The rows, in menu order.
pub(in crate::egui_app) const TOOLS: &str = "Tools\u{2026}";
pub(in crate::egui_app) const MACHINES: &str = "Machines\u{2026}";
pub(in crate::egui_app) const POSTS: &str = "Post processors\u{2026}";
pub(in crate::egui_app) const FIXTURES: &str = "Fixtures\u{2026}";
pub(in crate::egui_app) const RECIPES: &str = "Cut recipes\u{2026}";

/// Which library a row opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum Library {
    Tools,
    Machines,
    Posts,
    Fixtures,
    Recipes,
}

/// Open `library` for the active setup (the implicit one when the document has none): the
/// Library menu row. The search goes through the same function (`open_in`).
pub(in crate::egui_app) fn open(ctx: &egui::Context, state: &mut State, library: Library) -> bool {
    use crate::egui_app::browser_pane::cut_recipe_dialog;
    // A cut recipes window is open already, maybe with a draft in it: it is only brought to the
    // front (its own open keeps what it has).
    let stays = if library == Library::Recipes { cut_recipe_dialog::prompts::is_open(ctx) } else { open_in(state, library) };
    if stays {
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, window_id(library)));
    }
    if library == Library::Recipes {
        open_in(state, library);
    }
    stays
}

/// The one way into a library window (the menu row and the command search): a window that is
/// open stays as it is, with the setup that it was opened for (its buttons act on that setup), and
/// `true` says so (the caller may bring it to the front). A window whose setup is gone is closed
/// with a word, and the library opens for the active setup. Cut recipes asks through the state,
/// as the Browser's menu does; its window keeps its own draft.
pub(in crate::egui_app) fn open_in(state: &mut State, library: Library) -> bool {
    let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
    // A window of the unnamed setup belongs to the first one once the document names setups.
    if let Some(first) = camcraft_app::setup::first(&state.world) {
        state.adopt_unnamed_owners(&first);
    }
    match library {
        Library::Tools => {
            if state.tool_library.is_some() {
                return true;
            }
            super::run::run_cmd(super::cmd::Cmd::Tools, state);
        }
        Library::Machines => {
            if owner_stays(state, state.machines_pane.window.clone(), "Machines") {
                return true;
            }
            state.machines_pane.window = None;
            state.open_machines_window(&setup);
        }
        Library::Posts => {
            if owner_stays(state, state.post_window.clone(), "Post processors") {
                return true;
            }
            state.post_window = None;
            state.open_post_window(&setup);
        }
        Library::Fixtures => {
            if let Some(why) = fixtures_refusal(state, &setup) {
                *state.status = format!("{FIXTURES}: {why}");
                return false;
            }
            if let Some(owner) = state.fixture_lib.as_ref().map(|d| d.setup().to_owned()) {
                if owner_stays(state, Some(owner), "Fixtures") {
                    return true;
                }
                state.fixture_lib = None;
            }
            state.open_fixture_library_insert(setup);
        }
        Library::Recipes => state.cut_recipe_apply = true,
    }
    false
}

/// Why `library` cannot be opened now, the one reason for the menu row and the search hit alike
/// (`None`: it can).
pub(in crate::egui_app) fn refusal(state: &State, library: Library) -> Option<&'static str> {
    match library {
        Library::Fixtures => fixtures_refusal(state, &camcraft_app::setup::active(&state.world).unwrap_or_default()),
        Library::Tools | Library::Machines | Library::Posts | Library::Recipes => None,
    }
}

/// The fixture library lives on disk: in the browser build the row is dark with the reason that
/// the command has.
fn fixtures_refusal(state: &State, setup: &str) -> Option<&'static str> {
    state.browser_build.then(|| crate::browser_files::refusal(&crate::state::CommandKind::FixtureLibraryInsertDialog(setup.to_owned()), false)).flatten()
}

/// Whether a window opened for `owner` still has its setup. When not, a word on the status line.
fn owner_stays(state: &mut State, owner: Option<String>, what: &str) -> bool {
    let Some(owner) = owner else { return false };
    let names = camcraft_app::setup::names(&state.world);
    // The unnamed setup is the owner only while the document names no setup. This is a second
    // guard, as it stands: the sweep and `open_in` rewrite the owner to the first setup before this
    // is asked, so no test can reach it alone; it is kept so that no later caller falls through.
    if owner.is_empty() && names.is_empty() || names.contains(&owner) {
        return true;
    }
    let of = if owner.is_empty() { "the unnamed setup".to_owned() } else { owner };
    *state.status = format!("{what}: the window of {of} closed, the setup is gone");
    false
}

/// Each frame: a library window whose setup is gone closes with a word, so that no button of it
/// acts on another setup or on none. (The machine editor keeps its draft: its Apply refuses by
/// name.)
pub(in crate::egui_app) fn close_gone_owners(state: &mut State) {
    if let Some(first) = camcraft_app::setup::first(&state.world) {
        state.adopt_unnamed_owners(&first);
    }
    if let Some(owner) = state.fixture_lib.as_ref().map(|d| d.setup().to_owned())
        && !owner_stays(state, Some(owner), "Fixtures")
    {
        state.fixture_lib = None;
        let said = state.status.to_string();
        *state.status = format!("{said} - its draft is dropped");
    }
    if state.machines_pane.window.is_some() && !owner_stays(state, state.machines_pane.window.clone(), "Machines") {
        state.machines_pane.window = None;
    }
    if state.post_window.is_some() && !owner_stays(state, state.post_window.clone(), "Post processors") {
        state.post_window = None;
    }
}

/// One library window of the program: the library it shows, its row in the menu, the salt of its
/// window id, and the file that draws it. The windows take their id from [`window_id`], the menu
/// builds its rows from this list, and the structural guard
/// (`tests/view_menu/library_guard.rs`) reads it: a library window with no entry here goes red.
#[cfg_attr(not(test), allow(dead_code))] // `file` is read by the guard test
pub(in crate::egui_app) struct LibraryWindow {
    pub library: Library,
    pub row: &'static str,
    pub id: &'static str,
    pub file: &'static str,
}

/// The library windows, in menu order.
pub(in crate::egui_app) const WINDOWS: [LibraryWindow; 5] = [
    LibraryWindow { library: Library::Tools, row: TOOLS, id: "tool-library", file: "tool_library_dialog/window.rs" },
    LibraryWindow { library: Library::Machines, row: MACHINES, id: "machines-window", file: "machines_window.rs" },
    LibraryWindow { library: Library::Posts, row: POSTS, id: "post-window", file: "post_process_window.rs" },
    LibraryWindow { library: Library::Fixtures, row: FIXTURES, id: "fixture-library", file: "fixture_library_dialog.rs" },
    LibraryWindow { library: Library::Recipes, row: RECIPES, id: "cut-recipe-dialog", file: "cut_recipe_dialog.rs" },
];

/// The window id of `library`'s window.
pub(in crate::egui_app) fn window_id(library: Library) -> egui::Id {
    egui::Id::unique(WINDOWS.iter().find(|w| w.library == library).map_or("", |w| w.id))
}

/// The rows of the Library menu, for the tests that read what it draws.
#[cfg(test)]
pub(in crate::egui_app) fn items_for_tests(state: &State) -> Vec<Item> {
    items(&mut Rows::default(), state)
}

/// The rows of the Library menu.
pub(super) fn items(rows: &mut Rows, state: &State) -> Vec<Item> {
    WINDOWS.iter().map(|w| rows.item(w.row, Act::Library(w.library)).off_because(refusal(state, w.library).map(str::to_owned))).collect()
}
