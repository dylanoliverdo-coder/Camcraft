//! #3892 (U1 of #3663), flow v2 slice 34a: the two list pages of the tool
//! library on the shared library scaffold. "This document" lists the tools
//! of the document, T1 first; "Library" lists the tools that can be added,
//! grouped by category, with the sources and the check "Fits <setup>". The
//! whole row is the click target; a double click or Enter opens the editor
//! on "This document" and adds the tool on "Library". The detail card shows
//! the selected tool (`tool_card`); the item actions are in the footer
//! (`item_actions`). The search matches the name, the type, the diameters,
//! the holder, the tool number, the part number and the vendor (`search`).
//! Provenance: our own pages over the SolidCraft kit's public controls
//! (flow v2 design 2.1); no HSMWorks material involved.

use std::rc::Rc;

use egui::{Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Column, StatusTone, catalog_footer, checkbox, icon_label_button, scope, status_line};

use camcraft_app::units::{self, Unit};

#[path = "list_holder.rs"]
pub(crate) mod holder;

/// A length in the document's unit, without the zeros at the end.
#[must_use]
pub(crate) fn compact(v_mm: f64, u: Unit) -> String {
    let prec = if u == Unit::Inches { 4 } else { 3 };
    let s = format!("{:.prec$}", units::to_display(v_mm, u));
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" { "0".to_owned() } else { s.to_owned() }
}

/// #7024: what the card says of the row's holder: its text with what the
/// collision checks read for it, and its gauge length with why it is unknown.
pub(super) fn holder_words(r: &ToolRow, u: Unit) -> [(String, String); 2] {
    let h = r.holder.as_ref();
    let mut gauge = holder::gauge(h, u);
    if h.is_some_and(|h| h.gauge.is_some()) {
        gauge = format!("{gauge} {}", u.suffix());
    }
    [(holder::cell(h, u), holder::cell_hint(h, &r.tool, u)), (gauge, holder::gauge_hint(h).to_owned())]
}

use super::shelf_rows::{self as rows, DIAMETER, FLUTE, FLUTES, KIND, MATERIAL, NAME, SOURCES, STAR, STATE, T, USED, View};
use crate::egui_app::library_view::list::{self, Hit, ListGroup, Marks};
use crate::egui_app::library_view::{self, Head};
use crate::state::{State, ToolHits, ToolRow, ToolSource};

/// The search box's hint, and its accessible name.
pub(crate) const SEARCH: &str = "Search tools";
/// The text when no row matches.
pub(crate) const NO_MATCH: &str = "No tool matches.";
/// The text of "This document" while the document has no tool.
pub(crate) const NO_TOOL: &str = "The document has no tool yet. Add one from the Library page.";
/// The mark of a library component that the document holds.
pub(crate) const IN_DOCUMENT: &str = "in document";
/// The check of the page "This document" (flow v2 design 4.6).
pub(crate) const GROUP: &str = "Group by machine";
/// The primary action of the Library page.
pub(crate) const ADD: &str = "Add to document";
const PICK_FIRST: &str = "Select a tool first";
const HOST: &str = "tool-library";

/// The list page that the window shows now: its rows and its view.
pub(super) fn shown(state: &mut State) -> Option<(ToolSource, Rc<ToolHits>, Rc<View>)> {
    let v = state.tool_library.as_ref()?;
    let source = v.source;
    let mut browse = v.shelf.of(source).browse.clone();
    browse.query.clone_from(&state.tool_search);
    let fits = v.shelf.fits;
    let (hits, view) = rows::view(state, source, &browse, fits);
    Some((source, hits, view))
}

/// The selected row of the page that the window shows.
pub(super) fn selected(state: &mut State) -> Option<ToolRow> {
    let (source, hits, view) = shown(state)?;
    let name = state.tool_library.as_ref()?.shelf.of(source).selected.clone()?;
    view.row(&name).and_then(|(_, r)| hits.rows.get(r.index)).cloned()
}

/// The primary action: its words, and why it is shut. "Add to document" on the
/// Library page; "Use for <operation>" on both pages of a window that was
/// opened for an operation.
pub(super) fn gate(state: &mut State) -> (String, Option<String>) {
    let picked = selected(state);
    if let Some((info, words)) = state.tool_use() {
        let why = match &picked {
            None => Some(PICK_FIRST.to_owned()),
            Some(r) if !info.accepts(r.tool.kind) => Some(format!("A {} operation does not cut with this kind of tool", info.label)),
            Some(_) => None,
        };
        return (format!("Use for {words}"), why);
    }
    let why = match picked {
        None => Some(PICK_FIRST.to_owned()),
        Some(r) if r.same => Some(match r.number {
            Some(n) => format!("The document has this tool as T{n}"),
            None => "The document has this tool".to_owned(),
        }),
        Some(_) => None,
    };
    (ADD.to_owned(), why)
}

/// The primary action on the selected tool. "Add to document" is one undo step
/// and the window stays open: a user adds several tools. "Use for" closes it.
pub(super) fn add(state: &mut State) {
    if gate(state).1.is_some() {
        return;
    }
    let Some(r) = selected(state) else { return };
    super::pick::choose(state, r);
}

/// Open the tool of a row that the user sees. The list comes back at the scroll
/// place that it has now, so nothing is to be scrolled into view.
pub(super) fn open_row(state: &mut State, name: &str) {
    state.open_tool_in_library(name);
    if let Some(v) = state.tool_library.as_mut() {
        v.shelf.document.reveal = None;
    }
}

/// Draw the page in the room that `ui` has left.
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let _s = crate::frame_cost::span("ui/tool_library.list");
    let Some(source) = state.tool_library.as_ref().map(|v| v.source) else { return };
    let mut refresh = false;
    scope(ui, |ui| {
        header(ui, state, source, &mut refresh);
        crate::egui_app::issues_card::tool_library_reasons::refusal_word(ui, state);
        if let Some(note) = state.tool_library.as_ref().and_then(|v| v.shelf.note.as_deref()) {
            status_line(ui, note, StatusTone::Dim);
        } else if let Some(why) = state.tool_list.mine.error.as_deref().filter(|_| source == ToolSource::Catalog) {
            crate::egui_app::unread_file::line(ui, "My tools", state.tool_list.mine.file.as_deref(), why);
        }
    });
    let top = ui.cursor().top() + Tokens::get().space_4;
    let room = ui.available_rect_before_wrap();
    let parts = library_view::split(ui, Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), room.bottom().max(top))));
    let Some((_, hits, view)) = shown(state) else { return };
    drop_hidden(state, source, &view);
    library_view::place(ui, "tools-list", parts.list, |ui| scope(ui, |ui| table(ui, state, source, &view, &parts)));
    library_view::place(ui, "tools-count", parts.count, |ui| scope(ui, |ui| catalog_footer(ui, &view.count)));
    library_view::place(ui, "tools-detail", parts.detail, |ui| {
        scope(ui, |ui| {
            let name = state.tool_library.as_ref().and_then(|v| v.shelf.of(source).selected.clone());
            let row = name.and_then(|n| view.row(&n)).and_then(|(_, r)| hits.rows.get(r.index)).cloned();
            super::tool_card::draw(ui, state, source, row.as_ref());
        });
    });
    if refresh {
        state.reload_component_library();
        state.reload_my_tools();
    }
}

/// The header row: the search, and on the Library page the sources, the
/// check "Fits <setup>" and Refresh.
fn header(ui: &mut Ui, state: &mut State, source: ToolSource, refresh: &mut bool) {
    let setup = rows::target(state).words;
    let Some(v) = state.tool_library.as_mut() else { return };
    let mut fits = v.shelf.fits;
    let mut by_machine = v.shelf.by_machine;
    let mut browse = std::mem::take(&mut v.shelf.of_mut(source).browse);
    browse.query = std::mem::take(&mut state.tool_search);
    let library = source == ToolSource::Catalog;
    if !library {
        // Each machine of the job shows its tools at the start.
        browse.open.get_or_insert_with(|| (0..64).collect());
    }
    let sources: &[&str] = if library { &SOURCES } else { &[] };
    library_view::header(ui, HOST, SEARCH, sources, &mut browse, |ui| {
        if library {
            *refresh = icon_label_button(ui, "Refresh", "refresh", true, false).on_hover_text("Read the library again").clicked();
            checkbox(ui, &format!("Fits {setup}"), &mut fits)
                .on_hover_text("Show only the tools of a kind that can be used here. It compares the kind only, never a length or a reach");
        } else {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                checkbox(ui, GROUP, &mut by_machine).on_hover_text("Show the tools under the machine whose setups use them");
            });
        }
    });
    state.tool_search.clone_from(&browse.query);
    if let Some(v) = state.tool_library.as_mut() {
        v.shelf.of_mut(source).browse = browse;
        v.shelf.fits = fits;
        v.shelf.by_machine = by_machine;
    }
}

/// A selection that no row shows is dropped, so no hidden tool stays the
/// target of an action.
fn drop_hidden(state: &mut State, source: ToolSource, view: &View) {
    let query = !state.tool_search.trim().is_empty();
    let Some(page) = state.tool_library.as_mut().map(|v| v.shelf.of_mut(source)) else { return };
    let Some(name) = page.selected.clone() else { return };
    let open = view.row(&name).is_some_and(|(slot, _)| {
        // The search text is State's, so the page's own copy may be empty.
        let one = view.groups.first().is_some_and(|g| g.label.is_empty());
        one || if query { !page.browse.closed.contains(&slot) } else { page.browse.is_open(slot, view.first) }
    });
    if !open {
        page.selected = None;
    }
}

fn table(ui: &mut Ui, state: &mut State, source: ToolSource, view: &View, parts: &library_view::Split) {
    let u = state.units();
    let (d_head, flute_head) = (format!("Ø {}", u.suffix()), format!("Flute {}", u.suffix()));
    let (heads, shown) = columns(source, parts.wide, &d_head, &flute_head);
    let empty = if source == ToolSource::Document && state.tool_search.trim().is_empty() { NO_TOOL } else { NO_MATCH };
    let query = state.tool_search.clone();
    let Some(page) = state.tool_library.as_mut().map(|v| v.shelf.of_mut(source)) else { return };
    let index = |n: Option<&str>| n.and_then(|n| view.row(n)).map(|(_, r)| r.index);
    let (selected, reveal) = (index(page.selected.as_deref()), index(page.reveal.take().as_deref()));
    let mut order = page.browse.order;
    // The search text lives in State; the shared list reads it from the page.
    page.browse.query = query;
    let browse = &mut page.browse;
    let mut hit = Hit::default();
    let marks = Marks { star: STAR, name: NAME, state: STATE };
    let host = if source == ToolSource::Document { "tools-document" } else { "tools-library" };
    library_view::table(ui, (host, parts.list), heads, &mut order, (!view.groups.is_empty(), empty), |ui, table| {
        let groups = view.groups.iter().map(|g| ListGroup { slot: g.slot, label: &g.label, rows: g.rows.as_slice() });
        hit = list::rows(ui, table, groups, (browse, view.first), (&shown, marks), (selected, reveal));
    });
    page.browse.order = order;
    if let Some(id) = hit.star.take() {
        super::my_tools::toggle(state, &id);
        return;
    }
    let row_at = |i: usize| view.groups.iter().flat_map(|g| &g.rows).find(|r| r.index == i);
    if let Some(row) = hit.chose.or(hit.assign).and_then(row_at) {
        page.selected = Some(row.pick.clone());
        if let Some(v) = state.tool_library.as_mut() {
            v.shelf.note = None;
        }
        if hit.assign.is_some() {
            match source {
                ToolSource::Document if state.tool_use().is_none() => open_row(state, &row.name),
                _ => add(state),
            }
        }
    }
}

/// The heads of a page and the columns that it shows.
fn columns<'a>(source: ToolSource, wide: bool, d_head: &'a str, flute_head: &'a str) -> (Vec<Head<'a>>, Vec<usize>) {
    let head = |number: usize, label: &'a str, column: Column<'a>| Head { number, label, column };
    let fixed = |number: usize, label: &'a str, w: f32| head(number, label, Column::new(label, 0.0).min_content_width(w));
    let t = || fixed(T, "T", 30.0);
    let name = |w: f32| head(NAME, "Name", Column::new("Name", 2.0).flex().min_content_width(w));
    let state = || fixed(STATE, "State", 74.0);
    let (heads, shown): (Vec<Head<'a>>, Vec<usize>) = match (source, wide) {
        (ToolSource::Document, true) => (
            vec![t(), name(170.0), head(KIND, "Kind", Column::new("Kind", 1.0).flex().min_content_width(96.0)), fixed(DIAMETER, d_head, 58.0), fixed(USED, "Used by", 86.0), state()],
            vec![T, NAME, KIND, DIAMETER, USED, STATE],
        ),
        (_, true) => (
            vec![
                fixed(STAR, "Fav", 40.0),
                name(150.0),
                fixed(DIAMETER, d_head, 58.0),
                fixed(FLUTE, flute_head, 74.0),
                fixed(FLUTES, "Fl.", 30.0),
                fixed(MATERIAL, "Material", 66.0),
                t(),
                state(),
            ],
            vec![STAR, NAME, DIAMETER, FLUTE, FLUTES, MATERIAL, T, STATE],
        ),
        (_, false) => (vec![t(), name(130.0), fixed(DIAMETER, d_head, 58.0), state()], vec![T, NAME, DIAMETER, STATE]),
    };
    (heads, shown)
}
