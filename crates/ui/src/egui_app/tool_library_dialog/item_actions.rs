//! #4335 (U9 of #3663), flow v2 slice 34a: the five item actions at the
//! left of the tool library's footer, in the order of flow v2 2.3: New...
//! (a new tool, an indexable mill), Duplicate, Edit...,
//! Import... (the import mode of #899, the holders choice of #889 and the
//! file) and More (Export..., Convert to components..., Tool components...,
//! Remove..., Remove unused...). They take the place of the six header buttons and act on the
//! selected tool. Each document change is the command that the old buttons
//! queued.
//! Provenance: our own actions after the #3663 mock-up and the SolidCraft
//! kit's menus; no HSMWorks material involved.

use egui::Ui;
use solidcraft_ui_kit::{Item, Menu};

use crate::actions;
use crate::browser_files::NEEDS_PICKER;
use crate::egui_app::layout::{button, button_enabled, kit_menu, shelf_popup};
use crate::egui_app::library_view::item_menu::entry;
use crate::state::{CommandKind, State, ToolSource};
use camcraft_app::commands::ImportMode;

/// The menus and buttons of the row.
pub(crate) const NEW: &str = "New...";
pub(crate) const DUPLICATE: &str = "Duplicate";
pub(crate) const EDIT: &str = "Edit...";
/// The same for a shipped item: it opens read-only.
pub(crate) const OPEN: &str = "Open";
pub(crate) const IMPORT: &str = "Import...";
pub(crate) const MORE: &str = "More";
/// The entries of New....
pub(crate) const NEW_TOOL: &str = "New tool…";
/// The entries of More.
pub(crate) const EXPORT: &str = "Export…";
pub(crate) const COMPONENTS: &str = "Tool components…";
pub(crate) const REMOVE: &str = "Remove…";
pub(crate) const SAVE_MINE: &str = "Save to My tools";
/// The file button of the Import... menu.
pub(crate) const CHOOSE_FILE: &str = "Choose a library file…";
/// Why an action waits.
const PICK_FIRST: &str = "Select a tool first";
pub(crate) const CLOSE_FIRST: &str = "Close the editor first";
const SHIPPED: &str = "A shipped tool is part of CamCraft";
const ON_DOCUMENT: &str = "Select a tool on the page \"This document\"";

/// The footer's left slot on a list page, and (`editing`) of an open tool: there
/// Duplicate and More only.
pub(super) fn draw(ui: &mut Ui, state: &mut State, source: ToolSource, editing: bool) {
    let picked = super::list::selected(state);
    let document = source == ToolSource::Document;
    let mine = picked.as_ref().filter(|_| document).map(|r| r.name.clone());
    let own = picked.as_ref().is_some_and(|r| r.mine);
    let first = picked.is_none().then_some(PICK_FIRST);
    let no_folder = super::my_tools::no_folder(state);
    // While the editor is open, the actions that would replace it wait.
    let busy = editing.then_some(CLOSE_FIRST);
    // What copies the stored tool waits for an edit that is not applied.
    let dirty = unapplied(state, editing);
    if !editing {
        kit_menu(ui, "tool-library-new", NEW, 0.0, |ui| {
            if entry(ui, NEW_TOOL, None) {
                actions::begin_new_tool(state);
            }
            if entry(ui, super::indexable_mill::OPEN, None) {
                state.open_indexable_mill();
            }
        })
        .on_hover_text("Make a new tool in this document");
    }
    duplicate(ui, state, source, editing);
    if !editing {
        let (words, tip) = if document { (EDIT, "Edit the selected tool of this document") } else { (OPEN, "Show the selected tool with its drawing over the whole window. To edit it, add it to the document") };
        if button_enabled(ui, picked.is_some(), words).on_hover_text(tip).on_disabled_hover_text(PICK_FIRST).clicked() {
            match &mine {
                Some(name) => super::list::open_row(state, name),
                None => {
                    if let Some(v) = state.tool_library.as_mut() {
                        v.shelf.whole = Some(Default::default());
                    }
                }
            }
        }
        if import_menu(ui, state) {
            state.import_tool_library_dialog();
        }
    }
    let mut remove = false;
    let editor = state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    let target = if editing { editor } else { mine.clone() };
    let blocked = if editing {
        (target.is_none() || state.library_draft_is_new()).then_some(CLOSE_FIRST)
    } else {
        first.or((!document && !own).then_some(SHIPPED))
    };
    kit_menu(ui, "tool-library-more", MORE, 0.0, |ui| {
        if entry(ui, EXPORT, dirty.as_deref()) {
            state.export_tool_library_dialog();
        }
        if entry(ui, super::convert::OPEN, busy) {
            state.open_convert();
        }
        if entry(ui, COMPONENTS, busy)
            && let Some(v) = state.tool_library.as_mut()
        {
            v.source = ToolSource::Library;
        }
        let shut = first.or((!document).then_some(ON_DOCUMENT)).or(no_folder).or(dirty.as_deref());
        if entry(ui, SAVE_MINE, shut)
            && let Some(r) = &picked
        {
            super::my_tools::copy(state, r, true);
        }
        remove |= entry(ui, REMOVE, blocked);
        // The menu is open: the job is read once for each of its frames only.
        let none = super::remove_unused::names(state).is_empty().then_some(super::remove_unused::NONE);
        if entry(ui, super::remove_unused::OPEN, none) {
            super::remove_unused::ask(state);
        }
    });
    if remove {
        if let Some(why) = blocked {
            if let Some(v) = state.tool_library.as_mut() {
                v.shelf.note = Some(why.into());
            }
        } else if let Some(name) = target {
            super::ask_tool_delete(state, &name);
        } else if let Some(r) = picked.filter(|r| r.mine)
            && let Some(v) = state.tool_library.as_mut()
        {
            v.shelf.remove = Some(r.name);
        }
    }
}

/// Why Duplicate, Export and Save to My tools wait: each copies the tool of the
/// document, which does not have the typed values yet.
fn unapplied(state: &State, editing: bool) -> Option<String> {
    let drafts = if editing { state.unapplied_drafts() } else { Vec::new() };
    (!drafts.is_empty()).then(|| super::frame::duplicate_dirty(&drafts))
}

/// Duplicate: a copy in the document, or (Library) in the user's own library.
pub(super) fn duplicate(ui: &mut Ui, state: &mut State, source: ToolSource, editing: bool) {
    let picked = super::list::selected(state);
    let document = source == ToolSource::Document;
    let dirty = unapplied(state, editing);
    let first = picked.is_none().then_some(PICK_FIRST);
    let shut = first.or(super::my_tools::no_folder(state).filter(|_| !document)).or(dirty.as_deref());
    let words = if document { "A new tool of this document, copied from the selected one with its holder (one undo step)" } else { "A copy in My tools" };
    if button_enabled(ui, shut.is_none(), DUPLICATE).on_hover_text(words).on_disabled_hover_text(shut.unwrap_or_default()).clicked()
        && let Some(r) = &picked
    {
        if document {
            state.pending.push_back(CommandKind::DuplicateTool(r.name.clone()));
        } else {
            super::my_tools::copy(state, r, false);
        }
    }
}

/// The ids of the Import… menu's rows.
const MODE_ADD: &str = "import-mode-add";
const MODE_UPDATE: &str = "import-mode-update";
const MODE_REPLACE: &str = "import-mode-replace";
const KEEP_NUMBERS: &str = "import-keep-numbers";
const HOLDERS: &str = "import-holders-setting";
const FILE: &str = "import-choose-file";

/// Import…: a menu on SolidCraft's kit menu (#5959) with the mode, the
/// link to the holders setting and the file row. Gives whether the file
/// row was picked.
fn import_menu(ui: &mut Ui, state: &mut State) -> bool {
    let r = button(ui, IMPORT).on_hover_text("import tools from a library file: pick what happens to a taken name, then the file");
    if !r.clicked() && !Menu::response_is_open(&r) {
        return false;
    }
    let mode = state.tool_import_mode;
    // A pick of a mode keeps the menu open.
    let choice = |id: &str, label: &str, m: ImportMode, tip: &str| Item {
        radio: true,
        checked: Some(mode == m),
        keep_open: true,
        tip: Some(tip.to_owned()),
        ..Item::action(id, label, "")
    };
    let keep_numbers = Item {
        checked: Some(state.keep_tool_numbers),
        keep_open: true,
        tip: Some("keep the file's tool numbers when free in the document; renumber any that collide".to_owned()),
        ..Item::action(KEEP_NUMBERS, "Keep free file numbers", "")
    };
    let file = Item { tip: Some("import tools from a CamCraft (.camtools/.json), PathPilot (.csv) or Hurco (.TCM) file (one undo step)".to_owned()), ..Item::action(FILE, CHOOSE_FILE, "") };
    let items = vec![
        Item::heading("A name the document has"),
        choice(MODE_ADD, "Add (rename duplicates)", ImportMode::Add, "an identical tool is skipped, a different tool of a taken name comes in as \"Name (2)\""),
        choice(MODE_UPDATE, "Update same-named", ImportMode::Update, "a same-named tool takes the file's definition in place (number kept; operations using it go Stale); new names are added"),
        choice(MODE_REPLACE, "Replace library", ImportMode::Replace, "update, and tools the file lacks are removed - refused if an operation uses one"),
        Item::sep(),
        keep_numbers,
        // #4494: the holders choice (#889) is a per-user setting now, in the
        // Settings window; the menu links to it.
        Item { tip: Some("Open this setting in the Settings window.".to_owned()), ..Item::action(HOLDERS, crate::egui_app::settings_moved::LINK_HOLDERS, "") },
        Item::sep(),
        file.off_because(state.in_browser(NEEDS_PICKER).map(str::to_owned)),
    ];
    match shelf_popup::button_items(&r, &items).map(|item| item.id) {
        Some(id) if id == MODE_ADD => state.tool_import_mode = ImportMode::Add,
        Some(id) if id == MODE_UPDATE => state.tool_import_mode = ImportMode::Update,
        Some(id) if id == MODE_REPLACE => state.tool_import_mode = ImportMode::Replace,
        Some(id) if id == KEEP_NUMBERS => state.keep_tool_numbers = !state.keep_tool_numbers,
        Some(id) if id == HOLDERS => crate::egui_app::settings_window::open_at(state, crate::egui_app::settings_window::Section::Tools),
        Some(id) if id == FILE => return true,
        _ => {}
    }
    false
}
