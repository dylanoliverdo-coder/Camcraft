//! The Issues rows of an operation that goes under or into the stock block of an
//! earlier setup with no operation (#9357). The post is not held, so each row is a
//! note. The words are those of the post
//! (`camcraft_app::operation::empty_block`).
//!
//! The read can walk the stock, so it runs once for each change of the document
//! (the #2238 frame-cost rule in `crates/ui/AGENTS.md`).
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex, PoisonError};

use camcraft_app::operation::empty_block;
use camcraft_app::posting::GateWarning;

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The document, its revision, and what was found.
type Found = (u64, u64, Arc<Vec<GateWarning>>);

/// The one slot.
#[derive(Default)]
pub(crate) struct BlockRows {
    slot: Mutex<Option<Found>>,
}

fn found(state: &State) -> Arc<Vec<GateWarning>> {
    let key = (state.history.identity(), state.doc_version);
    let mut slot = state.checks_cache.blocks.slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((id, docs, found)) = slot.as_ref()
        && (*id, *docs) == key
    {
        return Arc::clone(found);
    }
    let _span = crate::frame_cost::span("issues_block_rows");
    let found = Arc::new(empty_block::warnings(&state.world));
    *slot = Some((key.0, key.1, Arc::clone(&found)));
    found
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let row = |w: &GateWarning| IssueRow {
        level: Level::Note,
        cause: format!("{}: {}.", w.op, w.message),
        fix: Fix::Open(w.op.clone()),
        op: Some(w.op.clone()),
        say: Default::default(),
    };
    found(state).iter().map(row).collect()
}
