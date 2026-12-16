//! The document session (#6892, WP13 of #6875): one owner for the world,
//! the undo history, the project path, the disk stamp and the content
//! revision. A result made for an older revision is refused, not landed.
//!
//! Provenance: our own design; standard document and undo ownership, no
//! external code.

use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

pub use crate::commands::Revision;
use crate::commands::{Command, History};
use crate::project::DiskStamp;

/// One open document. The world is replaced only through
/// [`Session::replace`] or [`Session::reset`], which start a new revision,
/// so the revision is true for each change that goes through the session.
/// Each change of the history moves the revision too (see [`Revision`]).
pub struct Session {
    world: World,
    history: History,
    path: Option<PathBuf>,
    stamp: Option<DiskStamp>,
}

/// A result was made for a revision that is not the current one. The
/// caller drops the result and computes it again (Prime Directive: a
/// stale result never lands silently).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleRevision {
    /// The revision the result was made for.
    pub seen: Revision,
    /// The revision of the document now.
    pub now: Revision,
}

impl std::fmt::Display for StaleRevision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the document changed ({} -> {}): the result is stale and is refused",
            self.seen, self.now
        )
    }
}

impl std::error::Error for StaleRevision {}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    /// A blank, clean document with no file.
    #[must_use]
    pub fn new() -> Self {
        Self {
            world: crate::world::new_world(),
            history: History::default(),
            path: None,
            stamp: None,
        }
    }

    #[must_use]
    pub fn world(&self) -> &World {
        &self.world
    }

    #[must_use]
    pub fn history(&self) -> &History {
        &self.history
    }

    /// The history for a change. Each change of the history moves the
    /// revision, so this access cannot make the revision false.
    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }

    /// The world and the history together, for a call that needs both
    /// (`history.execute(world, ..)`, the live MCP call).
    pub fn parts(&mut self) -> (&World, &mut History) {
        (&self.world, &mut self.history)
    }

    /// Run an undoable command. The revision moves.
    pub fn execute(&mut self, command: impl Command + 'static) {
        self.history.execute(&self.world, command);
    }

    /// Undo one step; `false` when nothing was undone (the revision stays).
    pub fn undo(&mut self) -> bool {
        self.history.undo(&self.world)
    }

    /// Redo one step; `false` when nothing was redone (the revision stays).
    pub fn redo(&mut self) -> bool {
        self.history.redo(&self.world)
    }

    /// The content revision now.
    #[must_use]
    pub fn revision(&self) -> Revision {
        self.history.revision()
    }

    /// `Ok` only when `seen` is the current revision. A result made for a
    /// different revision, or for a different document, is refused.
    pub fn check(&self, seen: Revision) -> Result<(), StaleRevision> {
        let now = self.revision();
        if seen == now {
            Ok(())
        } else {
            Err(StaleRevision { seen, now })
        }
    }

    /// Put a loaded document in place of the current one: the world, its
    /// file and the file's stamp. The history starts clean and empty, and
    /// the revision moves.
    pub fn replace(&mut self, world: World, path: Option<PathBuf>, stamp: Option<DiskStamp>) {
        self.world = world;
        self.history.clear();
        self.path = path;
        self.stamp = stamp;
    }

    /// Start a new blank document with no file. The revision moves.
    pub fn reset(&mut self) {
        self.replace(crate::world::new_world(), None, None);
    }

    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Record the file of the document (after Save As). Not a content
    /// change: the revision stays.
    pub fn set_path(&mut self, path: Option<PathBuf>) {
        self.path = path;
    }

    #[must_use]
    pub fn stamp(&self) -> Option<&DiskStamp> {
        self.stamp.as_ref()
    }

    /// Record the disk stamp of the file after a save. Not a content
    /// change: the revision stays.
    pub fn set_stamp(&mut self, stamp: Option<DiskStamp>) {
        self.stamp = stamp;
    }
}
