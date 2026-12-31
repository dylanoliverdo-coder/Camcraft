//! Flow v2 slice 34a: the rows of the Tool library's two list pages on the
//! shared scaffold: "This document" (the tools of the document, T1 first)
//! and "Library" (the tools that can be added, grouped by category). The
//! searched rows come from State's cache (`list_rows`); this view adds the
//! source, the check "Fits <setup>", the sort, the groups and each cell's
//! words. Built when an input changes, never on a still frame. The check
//! compares the machine kind with the tool kind and nothing else (D33): a
//! flute length or a reach never hides or marks a tool.
//! Provenance: our own view over our own tool records (flow v2 design 2.1
//! and 2.2); no HSMWorks material involved.

use std::rc::Rc;

use camcraft_app::machine::Kind;
use camcraft_app::operation::{KindInfo, OpType};
use camcraft_app::units::{self, Unit};
use camcraft_app::tool_machines::{self, Carrier};
use camcraft_app::tools::ToolKind;
use camcraft_app::{machine, setup};

use super::categories;
use super::my_tools;
use crate::egui_app::browser_tree::kind_name;
use crate::egui_app::icons::Icon;
use crate::egui_app::library_view::list::ListRow;
use crate::egui_app::library_view::{Browse, sort};
use crate::egui_app::tool_icons;
use crate::machine_modes::tool_kind_offered_for;
use crate::state::{State, ToolHits, ToolRow, ToolSource};

/// The columns: the place of a cell's text in [`Row::cells`].
pub(crate) const T: usize = 0;
pub(crate) const NAME: usize = 1;
pub(crate) const KIND: usize = 2;
pub(crate) const DIAMETER: usize = 3;
pub(crate) const FLUTE: usize = 4;
pub(crate) const FLUTES: usize = 5;
pub(crate) const MATERIAL: usize = 6;
pub(crate) const USED: usize = 7;
pub(crate) const STATE: usize = 8;
pub(crate) const STAR: usize = 9;

/// The source segments of the Library page, in the order of `Browse::source`.
pub(crate) const SOURCES: [&str; 5] = ["All", "Shipped", MINE, "In project", "Favourites"];
/// The name of the user's own library, and the mark of its tools in a list.
/// The State column has words of its own, and they go by the name of a tool.
pub(crate) const MINE: &str = "My tools";
pub(crate) const ALL: usize = 0;
pub(crate) const SHIPPED: usize = 1;
pub(crate) const MY_TOOLS: usize = 2;
const IN_PROJECT: usize = 3;
pub(crate) const FAVOURITES: usize = 4;

pub(crate) const IN_USE: &str = "in use";
pub(crate) const IN_PROJECT_WORD: &str = "in project";

/// One tool of a list page.
#[derive(Clone, Debug)]
pub struct Row {
    /// Its place in the page's rows ([`ToolHits::rows`]).
    pub index: usize,
    /// What selects it ([`ToolRow::id`]).
    pub pick: String,
    /// Its name, which is its accessible name.
    pub name: String,
    /// Its id in the favourites; empty on the document's page.
    id: String,
    favorite: bool,
    /// [`MINE`] for a tool of the user: a shipped tool can have its name.
    note: &'static str,
    icon: Icon,
    pub cells: [String; 10],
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
        &self.id
    }
    fn favorite(&self) -> bool {
        self.favorite
    }
    fn refused(&self) -> bool {
        false
    }
    fn hover(&self) -> &str {
        self.cells.get(KIND).map_or("", String::as_str)
    }
    fn note(&self) -> &str {
        self.note
    }
    fn glyph(&self, ui: &mut egui::Ui) {
        tool_icons::glyph(ui, self.icon);
    }
}

/// The rows of one category, or of one machine on "This document".
#[derive(Clone, Debug)]
pub struct Group {
    pub slot: usize,
    /// The words of the group row; empty: one plain list without one.
    pub label: String,
    pub rows: Vec<Row>,
}

/// What a list page draws.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub groups: Vec<Group>,
    /// The line under the list.
    pub count: String,
    /// The group that is open at the start.
    pub first: usize,
}

impl View {
    /// The row of tool `id` with its group, if it passes the filters.
    #[must_use]
    pub fn row(&self, id: &str) -> Option<(usize, &Row)> {
        self.groups.iter().find_map(|g| g.rows.iter().find(|r| r.pick == id).map(|r| (g.slot, r)))
    }
}

/// Everything that the view is built from.
struct Key {
    hits: Rc<ToolHits>,
    source: ToolSource,
    segment: usize,
    order: sort::Order,
    fits: Option<Fit>,
    used: Vec<(String, usize)>,
    carriers: Option<Vec<Carrier>>,
    stars: Vec<String>,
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

/// What the check "Fits" compares with: the machine kind, and the kind of the
/// operation when the window was opened for one (D33: nothing else).
#[derive(Clone)]
pub(crate) struct Fit {
    pub machine: Kind,
    /// The words of the check: the operation, the setup or the machine.
    pub words: String,
    pub operation: Option<&'static KindInfo>,
}

impl PartialEq for Fit {
    fn eq(&self, o: &Self) -> bool {
        self.machine == o.machine && self.words == o.words && self.operation.map(|k| k.ty) == o.operation.map(|k| k.ty)
    }
}

/// The [`Fit`] of the open window: its operation, else the active setup, or the
/// machine of a document without setups.
pub(crate) fn target(state: &State) -> Fit {
    let machine = machine::kind_of(&state.world);
    match state.tool_use() {
        Some((info, words)) => Fit { machine, words, operation: Some(info) },
        None => Fit { machine, words: setup::active(&state.world).unwrap_or_else(|| "the machine".to_owned()), operation: None },
    }
}

/// The source that the Library page starts on (flow v2 2.2): "Favourites" when
/// it holds a starred tool, else "All".
pub(crate) fn start_source(state: &mut State) -> usize {
    let mine = state.tool_list.mine.tools();
    let marks = &state.session_prefs.library;
    let starred = mine.iter().any(|t| marks.tool_is_favorite(&my_tools::star_id(&t.name, true)))
        || camcraft_app::tools::catalog().iter().any(|(n, _)| marks.tool_is_favorite(&my_tools::star_id(n, false)));
    if starred { FAVOURITES } else { ALL }
}

/// (tool, operation count) of the whole document, in program order. A
/// suppressed operation counts: it still names its tool, and it holds the
/// removal of that tool. The table of a setup and the setup sheet list the
/// active operations alone.
pub(crate) fn uses(state: &State) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for (_, e) in setup::operation_order(&state.world) {
        let Some(op) = camcraft_app::model::operation_of(&state.world, &e) else { continue };
        match out.iter_mut().find(|(t, _)| *t == op.tool) {
            Some((_, n)) => *n += 1,
            None => out.push((op.tool, 1)),
        }
    }
    out
}

/// Whether a tool of `row`'s kind can be used: the operation takes the kind,
/// or, without one, some operation of that machine kind does.
pub(crate) fn fits(row: &ToolRow, to: &Fit) -> bool {
    match to.operation {
        Some(info) => info.accepts(row.tool.kind),
        None => tool_kind_offered_for(row.tool.kind, &[], &[to.machine]),
    }
}

/// The rows of `source` for what the user browses by now, and the view.
pub(crate) fn view(state: &mut State, source: ToolSource, browse: &Browse, fits_on: bool) -> (Rc<ToolHits>, Rc<View>) {
    let hits = state.tool_hits(source, &browse.query);
    let used = uses(state);
    let unit = state.units();
    let fits = (fits_on && source == ToolSource::Catalog).then(|| target(state));
    let by_machine = source == ToolSource::Document && state.tool_library.as_ref().is_some_and(|v| v.shelf.by_machine);
    let carriers = by_machine.then(|| tool_machines::of(&state.world));
    let stars = &state.session_prefs.library.favorite_tools;
    let c = &mut state.tool_list.shelf;
    let same = c.key.as_ref().is_some_and(|k| {
        Rc::ptr_eq(&k.hits, &hits) && k.source == source && k.segment == browse.source && k.order == browse.order && k.fits == fits && k.used == used && k.carriers == carriers && k.stars == *stars && k.unit == unit
    });
    if !same {
        c.view = Rc::new(match source {
            ToolSource::Document => document(&hits, browse, carriers.as_deref(), &used, unit),
            _ => build(&hits, browse, fits.as_ref(), (&used, stars), unit),
        });
        c.builds = c.builds.saturating_add(1);
        c.key = Some(Key { hits: Rc::clone(&hits), source, segment: browse.source, order: browse.order, fits, used, carriers, stars: stars.clone(), unit });
    }
    (hits, Rc::clone(&state.tool_list.shelf.view))
}

/// A length with the decimals of a field (three in mm, four in inch), so a
/// column of sizes lines up and sorts.
#[must_use]
pub(crate) fn size(v_mm: f64, u: Unit) -> String {
    units::len(v_mm, u, if u == Unit::Inches { 4 } else { 3 })
}

/// "3 operations", "1 operation", or nothing.
#[must_use]
pub(crate) fn operations(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => "1 operation".to_owned(),
        n => format!("{n} operations"),
    }
}

fn row(index: usize, r: &ToolRow, used: &[(String, usize)], u: Unit) -> Row {
    let t = &r.tool;
    let ops = used.iter().find(|(n, _)| *n == r.name).map_or(0, |(_, n)| *n);
    let state = match (r.in_document, ops) {
        (false, _) => "",
        (true, 0) => IN_PROJECT_WORD,
        (true, _) => IN_USE,
    };
    let number = r.number.map_or_else(|| if r.in_document { "?".to_owned() } else { String::new() }, |n| n.to_string());
    Row {
        index,
        pick: r.id(),
        name: r.name.clone(),
        id: String::new(),
        favorite: false,
        note: if r.mine { MINE } else { "" },
        icon: tool_icons::catalog_row_icon(t),
        cells: [
            number,
            r.name.clone(),
            kind_name(t.kind).to_owned(),
            size(t.diameter, u),
            size(t.flute_len, u),
            t.flutes.map_or_else(String::new, |z| z.to_string()),
            t.tool_material.map_or("", |m| m.label()).to_owned(),
            operations(ops),
            state.to_owned(),
            String::new(),
        ],
    }
}

/// "N tools", or "N of M tools" while something hides rows.
fn count(shown: usize, total: usize) -> String {
    if shown == total { format!("{total} tool{}", if total == 1 { "" } else { "s" }) } else { format!("{shown} of {total} tools") }
}

/// The group row of the tools that no operation uses.
pub(crate) const UNUSED: &str = "Not used by an operation";

/// The page "This document": the tools in the order of their numbers, in one
/// plain list, or under the machine that carries them (`tool_machines`).
fn document(hits: &ToolHits, browse: &Browse, carriers: Option<&[Carrier]>, used: &[(String, usize)], u: Unit) -> View {
    let mut rows: Vec<Row> = hits.hits.iter().filter_map(|i| hits.rows.get(*i).map(|r| row(*i, r, used, u))).collect();
    sort::apply(&mut rows, browse.order, |r, column| r.cells.get(column).map_or("", String::as_str));
    let mut words = vec![count(rows.len(), hits.rows.len())];
    let mut groups: Vec<Group> = match carriers {
        None => vec![Group { slot: 0, label: String::new(), rows }],
        Some(machines) => {
            words.extend((machines.len() > 1).then(|| format!("{} machines", machines.len())));
            let under = |c: &Carrier| rows.iter().filter(|r| c.tools.contains(&r.name)).cloned().collect();
            let mut out: Vec<Group> = machines.iter().enumerate().map(|(i, c)| Group { slot: i + 1, label: c.label(), rows: under(c) }).collect();
            let free = rows.iter().filter(|r| !machines.iter().any(|c| c.tools.contains(&r.name))).cloned().collect();
            out.push(Group { slot: 0, label: UNUSED.to_owned(), rows: free });
            out
        }
    };
    groups.retain(|g| !g.rows.is_empty());
    View { first: groups.first().map_or(0, |g| g.slot), groups, count: words.join(" · ") }
}

/// The page "Library": the tools that can be added, grouped by category.
fn build(hits: &ToolHits, browse: &Browse, to: Option<&Fit>, (used, stars): (&[(String, usize)], &[String]), u: Unit) -> View {
    let mut rows: Vec<(usize, Row)> = Vec::new();
    let mut unfit = 0_usize;
    for (index, r) in hits.hits.iter().filter_map(|i| hits.rows.get(*i).map(|r| (*i, r))) {
        let star = my_tools::star_id(&r.name, r.mine);
        let favorite = stars.contains(&star);
        let shown = match browse.source {
            SHIPPED => !r.mine,
            MY_TOOLS => r.mine,
            IN_PROJECT => r.in_document,
            FAVOURITES => favorite,
            _ => true,
        };
        if !shown {
            continue;
        }
        // A tool of the document keeps its row, unless the window looks for a
        // tool of one operation.
        if to.is_some_and(|to| (to.operation.is_some() || !r.in_document) && !fits(r, to)) {
            unfit += 1;
            continue;
        }
        let mut row = Row { id: star, favorite, ..row(index, r, used, u) };
        if r.name_taken() {
            row.cells[STATE] = "Name taken".into();
            row.cells[T].clear();
            row.cells[USED].clear();
        }
        // The star's cell is a mark, so a sort puts the favourites first.
        row.cells[STAR] = if favorite { "*".to_owned() } else { String::new() };
        rows.push((categories::slot_of(r.tool.kind), row));
    }
    sort::apply(&mut rows, browse.order, |(_, r), column| r.cells.get(column).map_or("", String::as_str));
    let shown = rows.len();
    let mut groups: Vec<Group> = categories::all().enumerate().map(|(slot, c)| Group { slot, label: categories::label(c).to_owned(), rows: Vec::new() }).collect();
    for (slot, row) in rows {
        if let Some(g) = groups.get_mut(slot) {
            g.rows.push(row);
        }
    }
    groups.retain(|g| !g.rows.is_empty());
    // What the check hides is always said (flow v2 2.2).
    // A new Drill starts at the drills, not at the first group that a Drill
    // can also use (chamfer mills): only that group stands open.
    let own = to.and_then(|to| to.operation).filter(|k| k.ty == OpType::Drill).map(|_| categories::slot_of(ToolKind::Drill));
    let own = own.filter(|slot| groups.iter().any(|g| g.slot == *slot));
    let hidden = to.filter(|_| unfit > 0).map(|to| format!("{unfit} do not fit {}", to.words));
    View {
        first: own.or(groups.first().map(|g| g.slot)).unwrap_or(0),
        groups,
        count: std::iter::once(count(shown, hits.rows.len())).chain(hidden).collect::<Vec<_>>().join(" · "),
    }
}
