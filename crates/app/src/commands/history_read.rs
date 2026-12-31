//! Read access to [`History`] and its content revision (#6892, WP13 of
//! #6875): a stamp that moves at each change of the world or the undo and
//! redo stacks that goes through the history.
//!
//! Provenance: our own design; a change counter over our own command history.

use std::sync::atomic::{AtomicU64, Ordering};

use super::History;

/// The content revision of a document (#6892). Each value is unique in the
/// process: two histories never share one, and a value never comes back
/// after an undo or a load. A result computed for one revision thus never
/// matches a different document or a later state of the same document.
///
/// The revision moves on `execute`, a done `undo` or `redo`, a committed
/// group, a group rollback and `clear` (a new or loaded document). It does
/// not move on `mark_clean`, a path or a disk stamp change, or a world
/// write that does not go through the history (an ephemeral command).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Revision(u64);

impl Revision {
    /// A fresh revision that no other history in this process holds.
    pub(super) fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// The raw value, for a log line or a cache key.
    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for Revision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "r{}", self.0)
    }
}

impl History {
    /// The content revision now. Compare it with the revision that a
    /// cached or computed result was made for: a different value means
    /// the result is stale.
    #[must_use]
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Give the history a fresh revision after a change.
    pub(super) fn bump_revision(&mut self) {
        self.revision = Revision::next();
    }

    /// Label of the top committed [`super::BatchCommand`], if any.
    #[must_use]
    pub fn top_label(&self) -> Option<&str> {
        self.done.last().and_then(|entry| entry.label.as_deref())
    }

    /// Id of the newest undo step, if any (#5890: the pick step a
    /// double-click folds into).
    #[must_use]
    pub fn top_id(&self) -> Option<u64> {
        self.done.last().map(|entry| entry.id)
    }

    /// True when the document differs from the last save or load: the
    /// history position is not the recorded saved position.
    pub fn is_dirty(&self) -> bool {
        self.saved != Some(self.done.len())
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Number of committed commands currently on the undo stack.
    #[must_use]
    pub fn done_len(&self) -> usize {
        self.done.len()
    }

    /// Identity of the document timeline; clearing history starts a new timeline.
    #[must_use]
    pub fn identity(&self) -> u64 {
        self.identity
    }

    /// Exact committed entries, preserved by Undo/Redo and unique across replacement edits.
    #[must_use]
    pub fn done_entry_ids(&self) -> Vec<u64> {
        self.done.iter().map(|entry| entry.id).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.done.is_empty() && self.redo.is_empty()
    }
}
