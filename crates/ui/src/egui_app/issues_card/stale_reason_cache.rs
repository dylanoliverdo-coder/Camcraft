//! Cached [`operation::stale_reason`] and edit-state lookup for [`super::rows`].
//!
//! Frame cost law: keyed on the document revision and full stale-reason inputs
//! (never `doc_version` alone), retaining zero still-frame rebuilds while
//! invalidating cleanly across geometry edits, parameter changes, and undo.
//! `State` owns the store (inside `ChecksCache`, next to `stale_lines`), so a
//! dropped or new `State` shares no entry, and a closed or replaced document
//! clears it (`State::forget_closed_document`).
//! Provenance: our own memo over our own staleness check; no HSMWorks material.

use std::sync::{Arc, Mutex, Weak};

use camcraft_app::geometry::Triangle;
use camcraft_app::model;
use camcraft_app::operation::{self, EditState, Height};
use camcraft_app::schema::Operation;
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::{Entity, World};

use crate::state::State;

const CAP: usize = 32;

#[derive(Clone, PartialEq)]
struct EntitySig {
    name: String,
    rev: u64,
    facets: Option<(usize, usize)>,
    sketch_ptr: Option<usize>,
}

/// The setup's stock as the reason reads it: its mesh allocation (pointer
/// and length) and the bits of its pose. A still frame compares these and
/// never walks the stock's triangles.
#[derive(Clone, PartialEq)]
struct StockSig {
    name: String,
    facets: Option<(usize, usize)>,
    pose: Option<[u64; 7]>,
}

#[derive(Clone, PartialEq)]
struct Key {
    docs: u64,
    name: String,
    op: Option<Operation>,
    tool: Option<Tool>,
    stock: Option<StockSig>,
    entities: Vec<EntitySig>,
}

struct Entry {
    key: Key,
    weak_facets: Vec<Weak<[Triangle]>>,
    words: StaleWords,
}

/// What a stale row says (#6387 slice 2), built once for each input change:
/// the reason, the edit state that the post gate's verdict gives, and the
/// typed heights that a re-pick keeps. The key holds the whole operation,
/// so a changed height or pick builds them again.
#[derive(Clone, Debug)]
pub(crate) struct StaleWords {
    pub(crate) why: String,
    pub(crate) state: EditState,
    pub(crate) kept: Vec<Height>,
}

/// The kept reasons of one `State`, and how many times one was built.
#[derive(Default)]
pub(crate) struct StaleReasons {
    memo: Mutex<Vec<Entry>>,
    #[cfg_attr(not(test), allow(dead_code))]
    builds: Mutex<u64>,
}

impl StaleReasons {
    /// Drop every kept reason (#6629): a closed or replaced document's rows
    /// never show again, and each entry's `Weak` handles would keep the old
    /// meshes' allocations alive until the next stale row.
    pub(crate) fn clear(&self) {
        if let Ok(mut memo) = self.memo.lock() {
            memo.clear();
        }
    }

    /// Whether a kept reason names the allocation `w` points at.
    #[cfg(test)]
    pub(crate) fn holds(&self, w: &Weak<[Triangle]>) -> bool {
        self.memo
            .lock()
            .is_ok_and(|memo| memo.iter().any(|e| e.weak_facets.iter().any(|v| Weak::ptr_eq(v, w))))
    }

    /// The reasons kept.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> usize {
        self.memo.lock().map_or(0, |memo| memo.len())
    }

    /// Rebuilds performed by [`reason_of`], for frame-cost counter tests.
    #[cfg(test)]
    pub(crate) fn builds(&self) -> u64 {
        self.builds.lock().map_or(0, |n| *n)
    }
}

fn facet_sig(tris: &Arc<[Triangle]>, weak_facets: &mut Vec<Weak<[Triangle]>>) -> (usize, usize) {
    weak_facets.push(Arc::downgrade(tris));
    (Arc::as_ptr(tris) as *const () as usize, tris.len())
}

fn stock_sig(w: &World, setup: Option<&str>, weak_facets: &mut Vec<Weak<[Triangle]>>) -> Option<StockSig> {
    let name = camcraft_app::setup::stock_entity_name(w, setup);
    let entity = model::find_by_name(w, &name)?;
    if !model::is_stock(w, &entity) {
        return None;
    }
    let facets = model::facets_of(w, &entity).map(|tris| facet_sig(&tris, weak_facets));
    let pose = model::transform_of(w, &entity).map(|l| {
        let [a, b, c, d] = l.rot;
        [l.pos.x, l.pos.y, l.pos.z, a, b, c, d].map(f64::to_bits)
    });
    Some(StockSig { name, facets, pose })
}

fn key_of(state: &State, e: &Entity, name: &str) -> (Key, Vec<Weak<[Triangle]>>) {
    let w = &state.world;
    let op = model::operation_of(w, e);
    let setup = op.as_ref().and_then(|o| o.setup.as_deref());
    let tool = op
        .as_ref()
        .and_then(|o| model::find_by_name(w, &o.tool))
        .and_then(|te| model::tool_of(w, &te));
    let mut weak_facets = Vec::new();
    let stock = stock_sig(w, setup, &mut weak_facets);
    let entities = model::named_entities(w)
        .into_iter()
        .map(|(ename, ent)| EntitySig {
            rev: model::rev_of(w, &ent),
            facets: model::facets_of(w, &ent).map(|tris| facet_sig(&tris, &mut weak_facets)),
            sketch_ptr: camcraft_app::sketch::sketch_of(w, &ent).map(|s| Arc::as_ptr(&s.data) as *const () as usize),
            name: ename,
        })
        .collect();
    let key = Key {
        docs: state.doc_version,
        name: name.to_owned(),
        op,
        tool,
        stock,
        entities,
    };
    (key, weak_facets)
}

/// Cached stale reason (the lifecycle tests read it alone).
#[cfg(test)]
pub(crate) fn reason_of(state: &State, e: &Entity, name: &str) -> String {
    words_of(state, e, name).why
}

/// Cached reason and edit state of a `Word::Stale` operation row (#6387 slice 2).
pub(crate) fn words_of(state: &State, e: &Entity, name: &str) -> StaleWords {
    let cache = &state.checks_cache.stale_reasons;
    let (key, weak_facets) = key_of(state, e, name);
    if let Ok(mut memo) = cache.memo.lock() {
        memo.retain(|entry| entry.weak_facets.iter().all(|w| w.strong_count() > 0));
        if let Some(i) = memo.iter().position(|entry| entry.key == key) {
            let entry = memo.remove(i);
            let words = entry.words.clone();
            memo.push(entry);
            return words;
        }
    }
    let _span = crate::frame_cost::span("ui/issues.stale_reason");
    if let Ok(mut n) = cache.builds.lock() {
        *n = n.saturating_add(1);
    }
    let why = operation::stale_reason(&state.world, e).unwrap_or_else(|| "its inputs changed".to_owned());
    let words = StaleWords {
        why,
        state: operation::edit_state_of(&state.world, e),
        kept: operation::kept_overrides(&state.world, e),
    };
    if let Ok(mut memo) = cache.memo.lock() {
        if memo.len() >= CAP {
            memo.remove(0);
        }
        memo.push(Entry {
            key,
            weak_facets,
            words: words.clone(),
        });
    }
    words
}
