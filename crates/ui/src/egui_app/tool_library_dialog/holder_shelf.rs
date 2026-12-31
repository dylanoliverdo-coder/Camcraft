//! Flow v2 slice 34b: the Holders page of the tool library on the shared
//! library scaffold: the search and the sources, the holders grouped by
//! spindle taper (the holders of the document first, then the taper of the
//! mounted machine), the detail card (`holder_view`) and the item actions of
//! its footer. A shipped holder is read-only: Duplicate makes a holder of the
//! document that Edit... opens in the holder form (`holder_form`). The view
//! is built when an input changes, never on a still frame.
//! Provenance: our own page over the shared library scaffold (flow v2 design
//! 2.1 to 2.3) and our own holder library; no HSMWorks material involved.

use std::collections::HashMap;
use std::rc::Rc;

use egui::{Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Column, catalog_footer, scope};

use camcraft_app::tool_body;
use camcraft_app::units::{self, Unit};

use super::holders::{self, items, machine_taper, range_text, rows as library, user_item, users};
use crate::egui_app::layout::{button_enabled, kit_menu};
use crate::egui_app::library_view::item_menu::entry;
use crate::egui_app::library_view::list::{self, Hit, ListGroup, ListRow, Marks};
use crate::egui_app::library_view::{self, Browse, Head, sort};
use crate::state::{ComponentAction, ComponentRow, HolderHits, State, holder_hits};

const NAME: usize = 0;
const CLAMP: usize = 1;
const RANGE: usize = 2;
const GAUGE: usize = 3;
const USED: usize = 4;
/// The source segments.
pub(crate) const SOURCES: [&str; 3] = ["All", "Shipped", "In project"];
const SHIPPED: usize = 1;
const IN_PROJECT: usize = 2;
const NO_MATCH: &str = "No holder matches.";
const PICK_FIRST: &str = "Select a holder first";
pub(crate) const READ_ONLY: &str = "A shipped holder is read-only: Duplicate it, then edit the copy";
/// The entries of the menus.
pub(crate) const NEW_HOLDER: &str = "New holder…";
pub(crate) const IMPORT_FILE: &str = "Holder file…";
pub(crate) const REMOVE: &str = "Remove";
const NO_TAPER: &str = "A straight-shank chuck states no shank size, so it has no copy";

/// The selected holder: a shipped one by its name, or one of the document by
/// its component id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Picked {
    Shipped(String),
    Mine(String),
}

/// One holder of the list. The holders of the document follow the library's
/// in `index`.
#[derive(Clone, Debug)]
pub struct Row {
    index: usize,
    pub name: String,
    /// The component id of a holder of the document.
    mine: Option<String>,
    cells: [String; 5],
}

impl ListRow for Row {
    fn index(&self) -> usize {
        self.index
    }
    fn key(&self) -> &str {
        &self.name
    }
    fn cell(&self, column: usize) -> &str {
        self.cells.get(column).map_or("", String::as_str)
    }
    fn id(&self) -> &str {
        &self.name
    }
    fn favorite(&self) -> bool {
        false
    }
    fn refused(&self) -> bool {
        false
    }
    fn hover(&self) -> &str {
        &self.name
    }
}

impl Row {
    fn is(&self, picked: &Picked) -> bool {
        match picked {
            Picked::Shipped(name) => self.mine.is_none() && self.name == *name,
            Picked::Mine(id) => self.mine.as_deref() == Some(id.as_str()),
        }
    }

    fn picked(&self) -> Picked {
        self.mine.clone().map_or_else(|| Picked::Shipped(self.name.clone()), Picked::Mine)
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    slot: usize,
    pub label: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub groups: Vec<Group>,
    pub count: String,
    first: usize,
}

impl View {
    /// The row of the picked holder, with its group.
    fn row(&self, picked: &Picked) -> Option<(usize, &Row)> {
        self.groups.iter().find_map(|g| g.rows.iter().find(|r| r.is(picked)).map(|r| (g.slot, r)))
    }
}

struct Key {
    hits: Rc<HolderHits>,
    rows: Rc<Vec<ComponentRow>>,
    users: HashMap<String, Vec<String>>,
    source: usize,
    order: sort::Order,
    machine: Option<String>,
    unit: Unit,
}

/// The view as last built.
#[derive(Default)]
pub struct Cache {
    key: Option<Key>,
    view: Rc<View>,
    /// How many times the view was built (the frame-cost tests read it).
    pub builds: u64,
}

impl Cache {
    /// The view that the last frame drew.
    #[cfg(test)]
    pub(crate) fn view(&self) -> Rc<View> {
        Rc::clone(&self.view)
    }
}

/// The view for the document and what the user browses by now.
fn view(state: &mut State, browse: &Browse) -> Rc<View> {
    let derived = state.component_derived(None);
    let hits = holder_hits(&browse.query, None, &items(), &derived.rows, user_item);
    let users = users(state);
    let machine = machine_taper(state);
    let unit = state.units();
    let c = &mut state.tool_list.holders;
    let same = c.key.as_ref().is_some_and(|k| {
        Rc::ptr_eq(&k.hits, &hits)
            && Rc::ptr_eq(&k.rows, &derived.rows)
            && k.users == users
            && k.source == browse.source
            && k.order == browse.order
            && k.machine == machine
            && k.unit == unit
    });
    if !same {
        c.view = Rc::new(build(&hits, &derived.rows, &users, browse, machine.as_deref(), unit));
        c.builds = c.builds.saturating_add(1);
        c.key = Some(Key { hits, rows: Rc::clone(&derived.rows), users, source: browse.source, order: browse.order, machine, unit });
    }
    Rc::clone(&c.view)
}

/// "3 tools", or nothing.
fn tools(n: usize) -> String {
    if n == 0 { String::new() } else { super::holder_view::count(n) }
}

fn build(hits: &HolderHits, user: &[ComponentRow], users: &HashMap<String, Vec<String>>, browse: &Browse, machine: Option<&str>, u: Unit) -> View {
    let library = library();
    let tapers = holders::tapers(&library, machine);
    let mut mine: Vec<Row> = Vec::new();
    if browse.source != SHIPPED {
        for (n, (r, _, used)) in hits.user.iter().filter_map(|n| user.get(*n).map(|r| (*n, r))) {
            let (_, tool) = super::components::sides(&r.component);
            let name = r.component.name().to_owned();
            let cells = [name.clone(), tool, String::new(), String::new(), tools(used.len())];
            mine.push(Row { index: library.len() + n, name, mine: Some(r.component.id().to_owned()), cells });
        }
    }
    let mut groups = vec![Group { slot: 0, label: holders::USER_HOLDERS.to_owned(), rows: mine }];
    groups.extend(tapers.iter().enumerate().map(|(i, t)| Group { slot: i + 1, label: holders::taper_label(t, machine), rows: Vec::new() }));
    for (n, r) in hits.library.iter().filter_map(|n| library.get(*n).map(|r| (*n, r))) {
        let used = users.get(&tool_body::holder_key(&r.name)).map_or(0, Vec::len);
        if browse.source == IN_PROJECT && used == 0 {
            continue;
        }
        let slot = tapers.iter().position(|t| *t == r.taper).map_or(1, |i| i + 1);
        if let Some(g) = groups.get_mut(slot) {
            let cells = [r.name.clone(), holders::clamp_text(&r.entry), range_text(&r.entry, u), units::len(r.entry.gauge_len, u, 2), tools(used)];
            g.rows.push(Row { index: n, name: r.name.clone(), mine: None, cells });
        }
    }
    for g in &mut groups {
        sort::apply(&mut g.rows, browse.order, |r, column| r.cells.get(column).map_or("", String::as_str));
    }
    groups.retain(|g| !g.rows.is_empty());
    let shown: usize = groups.iter().map(|g| g.rows.len()).sum();
    let total = hits.total();
    View {
        count: if shown == total { format!("{total} holders") } else { format!("{shown} of {total} holders") },
        first: groups.first().map_or(0, |g| g.slot),
        groups,
    }
}

/// The holder that is selected now.
pub(crate) fn picked(state: &State) -> Option<Picked> {
    let h = &state.tool_library.as_ref()?.holders;
    h.mine.clone().map(Picked::Mine).or_else(|| h.open.clone().map(Picked::Shipped))
}

/// Select `to` (view state).
fn pick(state: &mut State, to: Option<Picked>) {
    if let Some(v) = state.tool_library.as_mut() {
        (v.holders.open, v.holders.mine) = match to {
            Some(Picked::Shipped(n)) => (Some(n), None),
            Some(Picked::Mine(id)) => (None, Some(id)),
            None => (None, None),
        };
    }
}

/// Draw the page in the room that `ui` has left.
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let _s = crate::frame_cost::span("ui/tool_library.holders");
    let Some(v) = state.tool_library.as_mut() else { return };
    let mut browse = std::mem::take(&mut v.holders.browse);
    browse.query = std::mem::take(&mut v.holders.filter);
    // A holder that another page opened: its row shows, whatever hid it.
    let reveal = std::mem::take(&mut v.holders.reveal);
    scope(ui, |ui| {
        library_view::header(ui, "tool-holders", holders::SEARCH, &SOURCES, &mut browse, |_| {});
        if let Some(note) = state.tool_library.as_ref().and_then(|v| v.shelf.note.as_deref()) {
            solidcraft_ui_kit::status_line(ui, note, solidcraft_ui_kit::StatusTone::Dim);
        }
        crate::egui_app::issues_card::tool_library_reasons::refusal_word(ui, state);
    });
    let mut now = view(state, &browse);
    if reveal && let Some(p) = picked(state) {
        if now.row(&p).is_none() {
            browse.show_all();
            now = view(state, &browse);
        }
        if let Some((slot, _)) = now.row(&p) {
            browse.set_open(slot, true);
        }
    }
    // A selection that no row shows is no target of an action.
    if picked(state).is_some_and(|p| !now.row(&p).is_some_and(|(slot, _)| browse.is_open(slot, now.first))) {
        pick(state, None);
    }
    let top = ui.cursor().top() + Tokens::get().space_4;
    let room = ui.available_rect_before_wrap();
    let parts = library_view::split(ui, Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), room.bottom().max(top))));
    library_view::place(ui, "holders-list", parts.list, |ui| scope(ui, |ui| table(ui, state, &mut browse, &now, &parts, reveal)));
    library_view::place(ui, "holders-count", parts.count, |ui| scope(ui, |ui| catalog_footer(ui, &now.count)));
    let shown = picked(state);
    library_view::place(ui, "holders-detail", parts.detail, |ui| scope(ui, |ui| super::holder_view::card(ui, state, shown.as_ref())));
    if let Some(v) = state.tool_library.as_mut() {
        v.holders.filter = std::mem::take(&mut browse.query);
        v.holders.browse = browse;
    }
}

fn head<'a>(number: usize, label: &'a str, share: f32, w: f32) -> Head<'a> {
    let column = Column::new(label, share).min_content_width(w);
    Head { number, label, column: if share > 0.0 { column.flex() } else { column } }
}

fn table(ui: &mut Ui, state: &mut State, browse: &mut Browse, view: &View, parts: &library_view::Split, reveal: bool) {
    let u = state.units();
    let (range, gauge) = (format!("Clamps Ø {}", u.suffix()), format!("Gauge {}", u.suffix()));
    let mut heads = vec![head(NAME, "Name", 1.5, 150.0)];
    let mut shown = vec![NAME];
    if parts.wide {
        heads.extend([head(CLAMP, "Clamp", 1.0, 110.0), head(RANGE, &range, 0.0, 96.0), head(GAUGE, &gauge, 0.0, 74.0)]);
        shown.extend([CLAMP, RANGE, GAUGE]);
    }
    heads.push(head(USED, "Used by", 0.0, 66.0));
    shown.push(USED);
    let selected = picked(state).and_then(|p| view.row(&p).map(|(_, r)| r.index));
    let mut order = browse.order;
    let mut hit = Hit::default();
    // The page has no star.
    let marks = Marks { star: usize::MAX, name: NAME, state: USED };
    library_view::table(ui, ("tool-holders", parts.list), heads, &mut order, (!view.groups.is_empty(), NO_MATCH), |ui, table| {
        let groups = view.groups.iter().map(|g| ListGroup { slot: g.slot, label: &g.label, rows: g.rows.as_slice() });
        hit = list::rows(ui, table, groups, (&mut *browse, view.first), (&shown, marks), (selected, selected.filter(|_| reveal)));
    });
    browse.order = order;
    let row = hit.chose.or(hit.assign).and_then(|i| view.groups.iter().flat_map(|g| &g.rows).find(|r| r.index == i));
    if let Some(r) = row {
        pick(state, Some(r.picked()));
        if hit.assign.is_some() {
            open(state);
        }
    }
}

/// Open the selected holder over the whole window: one of the document in its
/// form, a shipped one read-only.
fn open(state: &mut State) {
    match picked(state) {
        Some(Picked::Mine(id)) => super::component_edit::open(state, &id),
        Some(Picked::Shipped(_)) => {
            if let Some(v) = state.tool_library.as_mut() {
                v.shelf.whole = Some(Default::default());
            }
        }
        None => {}
    }
}

/// Duplicate: `whole`: as the main button of an open shipped holder.
pub(super) fn duplicate(ui: &mut Ui, state: &mut State, whole: bool) {
    use super::item_actions::DUPLICATE;
    // Only a holder with a taper is a component that a copy can start from.
    let (source, why) = match picked(state) {
        Some(Picked::Shipped(n)) => (library().iter().any(|r| r.name == n && r.entry.taper.is_some()).then(|| format!("{}holder:{n}", camcraft_app::component_library::BUILTIN_PREFIX)), NO_TAPER),
        Some(Picked::Mine(id)) => (Some(id), NO_TAPER),
        None => (None, PICK_FIRST),
    };
    let r = if whole { crate::egui_app::layout::kit_primary(ui, source.is_some(), DUPLICATE) } else { button_enabled(ui, source.is_some(), DUPLICATE) };
    let clicked = r.on_hover_text("A copy in this document that you can edit (one undo step)").on_disabled_hover_text(why).clicked();
    if whole {
        scope(ui, |ui| solidcraft_ui_kit::text(ui, if source.is_some() { super::whole::COPY_HOLDER } else { NO_TAPER }, solidcraft_ui_kit::Text::Note("holder-copy")));
    }
    if clicked && let Some(id) = source {
        state.queue_component(ComponentAction::CopyAsUser { id });
    }
}

/// The footer's left slot: the five item actions.
pub(super) fn item_actions(ui: &mut Ui, state: &mut State) {
    use super::item_actions::{EDIT, EXPORT, IMPORT, MORE, NEW};
    let picked = picked(state);
    let first = picked.is_none().then_some(PICK_FIRST);
    let mut ask: Option<ComponentAction> = None;
    kit_menu(ui, "tool-holders-new", NEW, 0.0, |ui| {
        if entry(ui, NEW_HOLDER, None) {
            ask = Some(ComponentAction::CopyAsUser { id: holders::new_holder_id(&library(), machine_taper(state).as_deref()) });
        }
    })
    .on_hover_text("A holder of the machine's taper in this document, that you can edit (one undo step)");
    duplicate(ui, state, false);
    let shipped = matches!(picked, Some(Picked::Shipped(_)));
    let mine = match picked {
        Some(Picked::Mine(id)) => Some(id),
        _ => None,
    };
    let (words, tip) = if shipped { (super::item_actions::OPEN, "Show the selected holder with its drawing over the whole window") } else { (EDIT, "Edit the selected holder of this document") };
    if button_enabled(ui, first.is_none(), words).on_hover_text(tip).on_disabled_hover_text(PICK_FIRST).clicked() {
        open(state);
    }
    kit_menu(ui, "tool-holders-import", IMPORT, 0.0, |ui| {
        if entry(ui, IMPORT_FILE, state.in_browser(crate::browser_files::NEEDS_PICKER)) {
            state.import_holders_dialog();
        }
    })
    .on_hover_text(holders::IMPORT_HINT);
    let mut remove = false;
    let used = mine.as_ref().is_some_and(|id| !camcraft_app::tool_assembly::users_of(&state.world, id).is_empty());
    let shut = first.or(mine.is_none().then_some(READ_ONLY)).or(used.then_some("A tool uses this holder"));
    kit_menu(ui, "tool-holders-more", MORE, 0.0, |ui| {
        if entry(ui, EXPORT, None) {
            state.export_holders_dialog();
        }
        remove |= entry(ui, REMOVE, shut);
    });
    if remove {
        if let Some(why) = shut {
            if let Some(v) = state.tool_library.as_mut() {
                v.shelf.note = Some(why.into());
            }
        } else if let Some(id) = mine {
            ask = Some(ComponentAction::DeleteFromDocument { id });
        }
    }
    if let Some(a) = ask {
        state.queue_component(a);
    }
}
