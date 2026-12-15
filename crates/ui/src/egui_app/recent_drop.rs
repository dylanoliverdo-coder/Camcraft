//! The recent-files drop-downs (issue #662) under the ribbon's Open
//! (projects) and Model (models) buttons. With a recent list on hand
//! the button opens its list - the files newest first by name (full
//! path on hover; a gone file greyed with "(missing)" and refused by
//! name), "Clear recent", and "Browse…" for today's file dialog ("Import…"
//! on the Model list, #1876: a model is imported, not opened). With
//! no recents the button opens the dialog, unless installed examples
//! provide an "Open example" submenu. A pick queues `OpenRecent` / `ClearRecent`
//! / the dialog command, so the unsaved-changes prompt and the import
//! worker are Open's and Model's own; the door itself is view state.
//! Since #5959 the list is SolidCraft's kit menu popup.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no HSMWorks material.

use std::path::{Path, PathBuf};

use camcraft_app::recent::{RecentEntry, RecentKind};
use egui::{Rect, Ui};
use solidcraft_ui_kit::{Item, Menu, MenuAnchor};

use super::panes::{Cell, Cmd};
use crate::actions;
use crate::state::{CommandKind, State};

/// The bottom rows' captions (also their AccessKit labels).
pub(super) const CLEAR: &str = "Clear recent";
pub(super) const BROWSE: &str = "Browse…";
/// The hover of a greyed Open example row: the folder has no project.
pub(super) const NO_EXAMPLES: &str = "No example projects";
/// #1876: the Model list's dialog row.
pub(super) const IMPORT: &str = "Import…";

/// One row of a recent-files list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RecentRow {
    /// A remembered file.
    Entry(RecentEntry),
    /// Empty this list.
    Clear,
    /// Today's file dialog.
    Browse,
    /// The Model list's import dialog (#1876).
    Import,
    /// Installed projects beside the executable.
    Examples,
}

impl RecentRow {
    /// What the row reads (and its AccessKit label).
    pub(super) fn label(&self) -> String {
        match self {
            RecentRow::Entry(e) if e.missing => format!("{} (missing)", e.name),
            RecentRow::Entry(e) => e.name.clone(),
            RecentRow::Clear => CLEAR.to_owned(),
            RecentRow::Browse => BROWSE.to_owned(),
            RecentRow::Import => IMPORT.to_owned(),
            RecentRow::Examples => "Open example".to_owned(),
        }
    }

}

/// Which list a ribbon cell carries.
pub(super) fn kind_of(c: Cmd) -> Option<RecentKind> {
    match c {
        Cmd::Project => Some(RecentKind::Project),
        Cmd::Model => Some(RecentKind::Model),
        _ => None,
    }
}

/// The cell a list hangs under.
fn cmd_of(kind: RecentKind) -> Cmd {
    match kind {
        RecentKind::Project => Cmd::Project,
        RecentKind::Model => Cmd::Model,
    }
}

/// The dialog the Browse row (and an empty list's button) opens.
fn browse(state: &mut State, kind: RecentKind) {
    match kind {
        RecentKind::Project => actions::open_project(state),
        RecentKind::Model => actions::open_model_dialog(state),
    }
}

/// The Open / Model button: toggle its list for recents or examples, else
/// the dialog as before. Opening a list closes every other door.
pub(super) fn press(state: &mut State, kind: RecentKind) {
    if state.recent.list(kind).is_empty() && !has_examples(state, kind) {
        state.ribbon_recent_open = None;
        browse(state, kind);
        return;
    }
    if state.ribbon_recent_open == Some(kind) {
        state.ribbon_recent_open = None;
        return;
    }
    state.ribbon_recent_open = Some(kind);
    state.ribbon_more = None;
    state.ribbon_view_open = false;
    state.ribbon_theme_open = false;
}

/// The list's rows, in order: the files newest first, Clear recent, the
/// dialog row, and Open example when examples are installed.
pub(super) fn rows_of(state: &State, kind: RecentKind) -> Vec<RecentRow> {
    let mut rows: Vec<RecentRow> = state.recent_entries(kind).into_iter().map(RecentRow::Entry).collect();
    rows.push(RecentRow::Clear);
    rows.push(match kind {
        RecentKind::Project => RecentRow::Browse,
        RecentKind::Model => RecentRow::Import,
    });
    if has_examples(state, kind) {
        rows.push(RecentRow::Examples);
    }
    rows
}

/// Draw the open list, if any, under its button in `cells`. A list
/// whose button or entries are gone closes itself.
pub(super) fn draw(ui: &mut Ui, state: &mut State, id: egui::Id, cells: &[Cell], strip: Rect) {
    let ctx = ui.ctx().clone();
    let was = ctx.data(|d| d.get_temp::<Option<RecentKind>>(id.with("open"))).flatten();
    let button = state.ribbon_recent_open.and_then(|kind| cells.iter().find(|c| c.cmd == cmd_of(kind)).map(|c| (kind, c.rect)));
    let shown = button.filter(|(kind, _)| !state.recent.list(*kind).is_empty() || has_examples(state, *kind));
    ctx.data_mut(|d| d.insert_temp(id.with("open"), shown.map(|(kind, _)| kind)));
    let Some((kind, button)) = shown else {
        state.ribbon_recent_open = None;
        Menu::dismiss(&ctx, id);
        return;
    };
    if was != Some(kind) {
        Menu::dismiss(&ctx, id);
    }
    show(&ctx, state, kind, id, button, strip, was != Some(kind));
}

/// The id prefixes of the list's rows and of the example rows.
const ROW: &str = "recent:";
const EXAMPLE: &str = "recent-example:";

/// The open list on the kit's menu popup (#5959), under the button. A pick
/// acts and closes the list; Escape or a press outside it closes it.
fn show(ctx: &egui::Context, state: &mut State, kind: RecentKind, id: egui::Id, button: Rect, strip: Rect, just_opened: bool) {
    let rows = rows_of(state, kind);
    let examples = if rows.contains(&RecentRow::Examples) {
        example_directory(state).map(|dir| example_projects(&dir)).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut items = Vec::with_capacity(rows.len() + 1);
    for (k, row) in rows.iter().enumerate() {
        let row_id = format!("{ROW}{k}");
        let item = match row {
            RecentRow::Examples => {
                let children: Vec<Item> = examples
                    .iter()
                    .enumerate()
                    .map(|(k, path)| Item::action(&format!("{EXAMPLE}{k}"), &path.file_name().unwrap_or_default().to_string_lossy(), ""))
                    .collect();
                // An empty folder greys the row and says why on hover.
                let empty = children.is_empty().then(|| NO_EXAMPLES.to_owned());
                Item::submenu(&row_id, &row.label(), "", children).off_because(empty)
            }
            // A gone file stays pickable: the pick refuses it by name.
            RecentRow::Entry(e) => Item { tip: Some(e.path.display().to_string()), ..Item::action(&row_id, &row.label(), "") },
            _ => Item::action(&row_id, &row.label(), ""),
        };
        if matches!(row, RecentRow::Clear) {
            items.push(Item::sep());
        }
        items.push(item);
    }
    // The popup may grow below the ribbon strip, down the window.
    let bounds = ctx.content_rect().intersect(Rect::everything_below(strip.top()));
    let out = Menu::popup_with_bounds(ctx, id, MenuAnchor::Rect(button), &items, just_opened, bounds);
    if out.close {
        state.ribbon_recent_open = None;
    }
    let Some(picked) = out.picked else { return };
    if let Some(path) = picked.id.strip_prefix(EXAMPLE).and_then(|k| k.parse::<usize>().ok()).and_then(|k| examples.get(k)) {
        state.ribbon_recent_open = None;
        state.pending.push_back(CommandKind::OpenRecent(RecentKind::Project, path.clone()));
        return;
    }
    let Some(row) = picked.id.strip_prefix(ROW).and_then(|k| k.parse::<usize>().ok()).and_then(|k| rows.get(k)) else { return };
    state.ribbon_recent_open = None;
    match row.clone() {
        // Refused by name, never a crash: the file is gone.
        RecentRow::Entry(e) if e.missing => state.fail("Open", "open refused", e.refusal(kind)),
        RecentRow::Entry(e) => state.pending.push_back(CommandKind::OpenRecent(kind, e.path)),
        RecentRow::Clear => state.pending.push_back(CommandKind::ClearRecent(kind)),
        RecentRow::Browse | RecentRow::Import => browse(state, kind),
        RecentRow::Examples => {}
    }
}

fn has_examples(state: &State, kind: RecentKind) -> bool {
    kind == RecentKind::Project && example_directory(state).is_some()
}

/// Installed packages keep examples beside the executable, independent of CWD.
fn example_directory(state: &State) -> Option<PathBuf> {
    if state.browser_build {
        return None;
    }
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(err) => {
            diag_warn!("Open example: cannot locate the executable: {err}");
            return None;
        }
    };
    let directory = executable.parent()?.join("examples");
    // Keep packaged-directory fixtures local to their test thread.
    #[cfg(test)]
    let directory = example_tests::directory_override().unwrap_or(directory);
    directory.is_dir().then_some(directory)
}

/// List direct project files only; keep package order stable across platforms.
fn example_projects(directory: &Path) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(err) => {
            diag_warn!("Open example: cannot read {}: {err}", directory.display());
            return Vec::new();
        }
    };
    let mut paths = Vec::new();
    for entry in entries {
        match entry.and_then(|entry| Ok((entry.path(), entry.file_type()?))) {
            Ok((path, kind)) if kind.is_file() && path.extension().is_some_and(|ext| ext == "camproj") => paths.push(path),
            Ok(_) => {},
            Err(err) => diag_warn!("Open example: cannot read an entry in {}: {err}", directory.display()),
        }
    }
    paths.sort();
    paths
}

#[cfg(test)]
#[path = "../../tests/open_examples/mod.rs"]
mod example_tests;
