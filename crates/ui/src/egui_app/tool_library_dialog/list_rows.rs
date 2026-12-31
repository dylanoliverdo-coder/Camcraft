//! #4335 (U9 of #3663): builds the tool list's rows and the search's hits
//! into State's cache (`state_tool_list`). The rows of the shown source are
//! read once for each document version; the hits are built again only when
//! the rows, the search text or the unit change.
//! Provenance: our own caches over our own tool records; no HSMWorks
//! material involved.

use std::rc::Rc;

use camcraft_app::component::{ComponentKind, CuttingItem};
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::tools::{self, Tool};
use camcraft_app::{model, tool_body, tool_numbers};

use super::super::browser_tree::kind_name;
use super::categories;
use super::components::{kind_text, sides};
use super::search::{Facts, Query, haystack};
use crate::state::{LoadedLibrary, RowHolder, State, ToolHits, ToolRow, ToolSource};

/// A row with its search text.
fn row(name: String, tool: Tool, number: Option<u32>, holder: Option<RowHolder>, in_document: bool) -> ToolRow {
    let c = &tool.catalog;
    let text = haystack([
        name.as_str(),
        kind_name(tool.kind),
        categories::label(categories::category_of(tool.kind)),
        holder.as_ref().map_or("", |h| h.name.as_str()),
        c.part_number.as_deref().unwrap_or_default(),
        c.vendor.as_deref().unwrap_or_default(),
    ]);
    ToolRow { name, tool, number, holder, in_document, same: in_document, mine: false, text }
}

impl State {
    /// The rows of `source` as the document is now.
    fn read_tool_rows(&mut self, source: ToolSource) -> Vec<ToolRow> {
        let numbers = tool_numbers::numbers(&self.world).unwrap_or_default();
        match source {
            ToolSource::Document => {
                let mut rows: Vec<ToolRow> = self
                    .tool_names()
                    .into_iter()
                    .filter_map(|name| {
                        let e = model::find_by_name(&self.world, &name)?;
                        let tool = model::tool_of(&self.world, &e)?;
                        let number = numbers.iter().find(|(n, _)| *n == name).map(|(_, t)| *t);
                        let holder = super::list::holder::read(tool_body::body_of(&self.world, &e));
                        Some(row(name, tool, number, holder, true))
                    })
                    .collect();
                // The job's tools are listed T1 first, not newest first; a tool
                // with no number goes last.
                rows.sort_by_key(|r| r.number.unwrap_or(u32::MAX));
                rows
            }
            ToolSource::Catalog => {
                let mine = self.tool_list.mine.tools();
                // The document's tool of that name, and its number.
                let held = |n: &str| (model::find_by_name(&self.world, n).is_some(), numbers.iter().find(|(name, _)| name == n).map(|(_, t)| *t));
                // Flow v2 slice 35: the user's own tools stand before the shipped ones.
                let own = mine.iter().map(|t| {
                    let holder = super::list::holder::read(t.body.clone());
                    let (in_doc, number) = held(&t.name);
                    let same = in_doc && camcraft_app::my_tools::is_in(&self.world, t);
                    ToolRow { mine: true, same, ..row(t.name.clone(), t.tool.clone(), number, holder, in_doc) }
                });
                let shipped = tools::catalog().into_iter().filter(|(_, t)| crate::machine_modes::tool_kind_offered(&self.world, t.kind)).map(|(n, t)| {
                    let (in_doc, number) = held(n);
                    let same = in_doc && camcraft_app::my_tools::is_in(&self.world, &LibraryTool::bare(n, t.clone()));
                    ToolRow { same, ..row(n.to_owned(), t, number, None, in_doc) }
                });
                own.chain(shipped).collect()
            }
            ToolSource::Library => Vec::new(),
        }
    }

    /// The rows of `source` and the rows that match `query`.
    pub(crate) fn tool_hits(&mut self, source: ToolSource, query: &str) -> Rc<ToolHits> {
        let at = (self.doc_version, source);
        if self.tool_list.read_at != Some(at) {
            let rows = self.read_tool_rows(source);
            let c = &mut self.tool_list;
            c.builds.reads = c.builds.reads.saturating_add(1);
            c.read_at = Some(at);
            if *c.rows != rows {
                c.rows = Rc::new(rows);
                c.rev = c.rev.saturating_add(1);
            }
        }
        let unit = self.units();
        let c = &mut self.tool_list;
        let key = (c.rev, query.to_owned(), unit);
        if let Some((k, h)) = &c.hits
            && *k == key
        {
            return Rc::clone(h);
        }
        c.builds.hits = c.builds.hits.saturating_add(1);
        let q = Query::parse(query);
        let hits: Vec<usize> = c
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                if q.is_empty() {
                    return true;
                }
                let d = [r.tool.diameter, r.tool.shank_d];
                q.matches(&Facts { text: &r.text, diameters_mm: &d, number: r.number }, unit)
            })
            .map(|(i, _)| i)
            .collect();
        let h = Rc::new(ToolHits { rows: Rc::clone(&c.rows), hits });
        c.hits = Some((key, Rc::clone(&h)));
        h
    }

    /// The indexes of the library components that match `query`.
    pub(crate) fn component_hits(&mut self, lib: &LoadedLibrary, query: &str) -> Rc<Vec<usize>> {
        let unit = self.units();
        let c = &mut self.tool_list;
        let key = (lib.generation, query.to_owned(), unit);
        if let Some((k, h)) = &c.library
            && *k == key
        {
            return Rc::clone(h);
        }
        c.builds.library_hits = c.builds.library_hits.saturating_add(1);
        let q = Query::parse(query);
        let hits: Vec<usize> = lib
            .all
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                if q.is_empty() {
                    return true;
                }
                let comp = &l.component;
                let (machine, tool) = sides(comp);
                let text = haystack([comp.name(), comp.id(), kind_text(comp), machine.as_str(), tool.as_str()]);
                let d = match comp.kind() {
                    ComponentKind::CuttingItem(CuttingItem::Solid { tool, .. }) => vec![tool.diameter, tool.shank_d],
                    _ => Vec::new(),
                };
                q.matches(&Facts { text: &text, diameters_mm: &d, number: None }, unit)
            })
            .map(|(i, _)| i)
            .collect();
        let h = Rc::new(hits);
        c.library = Some((key, Rc::clone(&h)));
        h
    }
}
