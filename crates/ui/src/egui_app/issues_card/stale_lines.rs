//! The warning and struck-fixture lines of the Stale rows, built once per
//! change (#6185; the #2201 per-frame rule in `crates/ui/AGENTS.md`). The
//! lines come from `op_page::status_text`, which clones the toolpath's
//! warnings, so a frame with no edit must not build them again. The key is
//! the document's edit revision plus the stored generation stamp and the
//! counts that a generation changes without an edit. `State` owns the cache
//! (inside `ChecksCache`, never a widget).
//! Provenance: our own code; no HSMWorks material.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use camcraft_app::operation::GenStamp;

use crate::state::State;

/// What the lines read of one operation.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    docs: u64,
    stamp: Option<GenStamp>,
    warnings: usize,
    moves: usize,
}

/// One operation's lines and the key they were built under.
type Entry = (Key, Arc<Vec<String>>);

/// The cached lines of each operation, and how many times they were built.
#[derive(Default)]
pub(crate) struct StaleLines {
    by_op: Mutex<HashMap<String, Entry>>,
    #[cfg_attr(not(test), allow(dead_code))]
    built: Mutex<usize>,
}

impl StaleLines {
    /// How many times the lines were built (the counter test reads it).
    #[cfg(test)]
    pub(crate) fn built(&self) -> usize {
        self.built.lock().map_or(0, |n| *n)
    }

    /// How many operations hold cached lines (the prune test reads it).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.by_op.lock().map_or(0, |m| m.len())
    }

    /// Keep only the entries of the operations in `live` (the Stale ones):
    /// a deleted, renamed or regenerated operation leaves no entry behind.
    pub(crate) fn retain(&self, live: &[String]) {
        if let Ok(mut map) = self.by_op.lock() {
            map.retain(|name, _| live.iter().any(|l| l == name));
        }
    }
}

/// The lines of operation `name`, from the cache while the key is unchanged.
pub(crate) fn lines_of(state: &State, name: &str, stamp: Option<GenStamp>, warnings: usize, moves: usize) -> Arc<Vec<String>> {
    let key = Key { docs: state.doc_version, stamp, warnings, moves };
    let cache = &state.checks_cache.stale_lines;
    if let Ok(map) = cache.by_op.lock()
        && let Some((k, v)) = map.get(name)
        && *k == key
    {
        return Arc::clone(v);
    }
    let _span = crate::frame_cost::span("issues_stale_lines");
    let fresh = Arc::new(crate::egui_app::op_page::status_text(state, name).2);
    if let Ok(mut map) = cache.by_op.lock() {
        map.insert(name.to_owned(), (key, Arc::clone(&fresh)));
    }
    if let Ok(mut n) = cache.built.lock() {
        *n += 1;
    }
    fresh
}
