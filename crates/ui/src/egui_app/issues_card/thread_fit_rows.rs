//! The reason behind the Threading pitch's state word (#6383): an insert as
//! wide as the pitch or wider is a row of the Issues card, once, with the
//! Choose-tool fix. The page shows the word only. A still frame builds
//! nothing (the #2238 frame-cost rule in `crates/ui/AGENTS.md`): the walk
//! borrows each operation in place, tests Threading on the borrow, and
//! compares the stored inputs - the tool's width and kind, the pitch
//! and the tolerance (the row's text reads no more) - with the live ones where they stand, never
//! `doc_version`. No key value, no Vec and no String is built unless an
//! input changed. Entries of an operation that was not seen are dropped on
//! each collect, so a deleted or renamed operation and a newly opened
//! document leave no entry. The predicate is Generate's own.
//! Provenance: our own code over `camcraft_app::operation::thread_fit_advice`;
//! no HSMWorks material.

use std::sync::Mutex;

use camcraft_app::operation::OpParams;
use camcraft_app::schema::{Name, Operation};
use camcraft_app::tools::ToolKind;
use camcraft_app::operation;

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// One Threading operation: the inputs its row was built from, and the row.
struct Entry {
    name: String,
    /// The tool's width and kind, `None` while the name is no tool.
    tool_seen: Option<(f64, ToolKind)>,
    pitch: f64,
    tolerance: f64,
    row: Option<IssueRow>,
    /// Marked on each collect; an entry not seen is dropped.
    seen: bool,
}

impl Entry {
    /// Whether the stored inputs are the live ones (compared in place).
    fn reads(&self, pitch: f64, tolerance: f64, tool_seen: Option<(f64, ToolKind)>) -> bool {
        self.pitch.to_bits() == pitch.to_bits() && self.tolerance.to_bits() == tolerance.to_bits() && self.tool_seen == tool_seen
    }
}

/// One entry for each Threading operation, keyed by its inputs.
#[derive(Default)]
pub(crate) struct ThreadFitRows {
    entries: Mutex<Vec<Entry>>,
}

impl ThreadFitRows {
    /// How many entries the cache holds (the leak test reads it).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.lock().map(|e| e.len()).unwrap_or(0)
    }

    /// How many entries were built or rebuilt (the still-frame test reads it).
    #[cfg(test)]
    pub(crate) fn builds() -> usize {
        BUILDS.with(std::cell::Cell::get)
    }
}

#[cfg(test)]
thread_local! {
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The width and kind of the tool called `name`, read in place.
fn tool_seen(w: &flecs_ecs::prelude::World, name: &str) -> Option<(f64, ToolKind)> {
    let mut seen = None;
    w.each_entity::<(&Name, &camcraft_app::schema::ToolDef)>(|_, (n, def)| {
        if n.0 == name {
            seen = Some((def.tool.width, def.tool.kind));
        }
    });
    seen
}

/// Add the rows of every Threading operation whose insert is too wide.
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    let w = &state.world;
    let Ok(mut entries) = state.checks_cache.thread_fit.entries.lock() else { return };
    w.each_entity::<(&Name, &Operation)>(|_, (name, op)| {
        let OpParams::Threading { pitch, tolerance, .. } = &op.params else { return };
        let seen = tool_seen(w, &op.tool);
        let at = entries.iter().position(|x| x.name == name.0);
        if let Some(i) = at
            && entries[i].reads(*pitch, *tolerance, seen)
        {
            entries[i].seen = true;
            return;
        }
        let _span = crate::frame_cost::span("issues_thread_fit");
        #[cfg(test)]
        BUILDS.with(|n| n.set(n.get() + 1));
        let row = operation::thread_fit_advice(w, &name.0, op)
            .map(|cause| IssueRow { level: Level::Review, cause, fix: Fix::ChooseTool(name.0.clone()), op: None, say: Default::default() });
        let entry = Entry { name: name.0.clone(), tool_seen: seen, pitch: *pitch, tolerance: *tolerance, row, seen: true };
        match at {
            Some(i) => entries[i] = entry,
            None => entries.push(entry),
        }
    });
    entries.retain_mut(|x| std::mem::replace(&mut x.seen, false));
    for x in entries.iter() {
        if let Some(row) = &x.row {
            out.push(row.clone());
        }
    }
}
