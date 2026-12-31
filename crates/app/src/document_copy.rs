//! The document copy (#7054): a separate world built from the live
//! document through the project file, so a long post can run off the
//! window's thread. [`Staged::of`] reads the live world on the caller's
//! thread; [`Staged::into_world`] builds the copy on any thread and
//! proves it: no load notes, the copy collects to the same file, and each
//! session value that the post reads and the file does not hold is
//! carried and read back equal. What the copy cannot hold routes the post
//! back to the window ([`NotCopyable`]).
//!
//! Provenance: our own design over CamCraft's project save and load
//! (`project::collect`, `project::apply_noted`); no outside source.

pub mod census;
pub mod twin;

use std::hash::Hasher;

use flecs_ecs::prelude::*;

use crate::project::{self, ProjectFile};
use crate::schema::{GeomPrint, StockSourceOnly};
use crate::stock_sim::{carry_engine, with_carry_engine, Backend};
use crate::{model, session_files, world};

/// Why the document cannot be copied: the post runs in the window, and
/// its status says this cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotCopyable {
    pub cause: String,
}

impl NotCopyable {
    fn new(cause: impl Into<String>) -> Self {
        Self { cause: cause.into() }
    }
}

impl std::fmt::Display for NotCopyable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.cause)
    }
}

/// The live document, read on the caller's thread: the project file, the
/// session values the file does not hold, and the caller's carry engine.
pub struct Staged {
    file: ProjectFile,
    /// The incoming-stock acknowledgement of each stock that holds one,
    /// by stock entity name (session-only: the file never saves it).
    acknowledged: Vec<(String, GeomPrint)>,
    engine: Backend,
}

/// The copy of a document: its own world, posted on the carry engine of
/// the thread that staged it.
pub struct DocumentCopy {
    world: World,
    engine: Backend,
}

impl DocumentCopy {
    /// The copy's world.
    #[must_use]
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Run `f` on the copy with the staging thread's carry engine (the
    /// engine is per thread).
    pub fn run<R>(&self, f: impl FnOnce(&World) -> R) -> R {
        with_carry_engine(self.engine, || f(&self.world))
    }
}

impl Staged {
    /// Read the live document. Refuses ([`NotCopyable`]) when the session
    /// file store holds a post or a machine (that store is per thread), or
    /// when the world holds a component that the census does not class or
    /// that a copy cannot hold.
    pub fn of(world: &World) -> Result<Staged, NotCopyable> {
        let posts = session_files::post_names();
        let machines = session_files::machine_names();
        if !posts.is_empty() || !machines.is_empty() {
            let names: Vec<String> = posts.into_iter().chain(machines).collect();
            return Err(NotCopyable::new(format!("session files are open: {}", names.join(", "))));
        }
        census::guard(world)?;
        Ok(Staged {
            file: project::collect(world),
            acknowledged: acknowledgements(world),
            engine: carry_engine(),
        })
    }

    /// The value of this document, to compare later ([`DocumentPrint`]).
    pub fn print(&self) -> Result<DocumentPrint, NotCopyable> {
        DocumentPrint::of(&self.file, self.acknowledged.clone())
    }

    /// Build and prove the copy. Call it on the thread that posts, never
    /// on the window's thread (S3 note, the landing fallback included): a
    /// new world empties the carried-body cache of the thread it is built
    /// on, so a copy built in the frame makes the next post in the
    /// window walk its carried stock again. A copy that does not save as
    /// the document, or that opens with notes, is [`NotCopyable`].
    pub fn into_world(self) -> Result<DocumentCopy, NotCopyable> {
        let staged = serde_json::to_string(&self.file)
            .map_err(|e| NotCopyable::new(format!("the document did not serialize: {e}")))?;
        let copy = world::new_world();
        let notes = project::apply_noted(&copy, self.file)
            .map_err(|e| NotCopyable::new(format!("the copy did not open: {e}")))?;
        if !notes.is_empty() {
            return Err(NotCopyable::new(format!("the copy opened with notes: {}", notes.join("; "))));
        }
        for (stock, print) in &self.acknowledged {
            acknowledge(&copy, stock, print)?;
        }
        let again = serde_json::to_string(&project::collect(&copy))
            .map_err(|e| NotCopyable::new(format!("the copy did not serialize: {e}")))?;
        if again != staged {
            return Err(NotCopyable::new("the copy does not save as the document"));
        }
        if acknowledgements(&copy) != self.acknowledged {
            return Err(NotCopyable::new("the copy lost an incoming-stock acknowledgement"));
        }
        Ok(DocumentCopy { world: copy, engine: self.engine })
    }
}

/// What a staged document is, as a value to compare (#7054 S3): the length
/// and two hashes of the project text, and the session values that the post
/// reads. The post job takes it at the press and compares it when it lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentPrint {
    bytes: u64,
    hash: [u64; 2],
    acknowledged: Vec<(String, GeomPrint)>,
}

impl DocumentPrint {
    /// The fingerprint for a queued window-only post, which may have
    /// session files or components that prevent a worker copy.
    pub fn of_live(world: &World) -> Result<Self, NotCopyable> {
        Self::of(&project::collect(world), acknowledgements(world))
    }

    fn of(file: &ProjectFile, acknowledged: Vec<(String, GeomPrint)>) -> Result<Self, NotCopyable> {
        let mut text = Hashing::default();
        text.hash[1].write_u8(1);
        serde_json::to_writer(&mut text, file)
            .map_err(|e| NotCopyable::new(format!("the document did not serialize: {e}")))?;
        let hash = [text.hash[0].finish(), text.hash[1].finish()];
        Ok(Self { bytes: text.bytes, hash, acknowledged })
    }

    /// `world` is still this document: a post of it now reads the same
    /// input. A document that can no longer be staged is not the same one.
    #[must_use]
    pub fn still(&self, world: &World) -> bool {
        Staged::of(world).and_then(|s| s.print()).is_ok_and(|now| now == *self)
    }
}

/// A writer that counts and hashes the text and keeps none of it.
#[derive(Default)]
struct Hashing {
    bytes: u64,
    hash: [std::hash::DefaultHasher; 2],
}

impl std::io::Write for Hashing {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        for h in &mut self.hash {
            h.write(buf);
        }
        self.bytes = self.bytes.saturating_add(buf.len() as u64);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Each stock's incoming-stock acknowledgement, in name order.
fn acknowledgements(world: &World) -> Vec<(String, GeomPrint)> {
    model::named_entities(world)
        .into_iter()
        .filter_map(|(name, entity)| {
            entity
                .entity_view(world)
                .try_get::<&StockSourceOnly>(|mark| mark.incoming_stock_print)
                .flatten()
                .map(|print| (name, print))
        })
        .collect()
}

/// Set `print` as the acknowledgement of the copy's stock `stock`.
fn acknowledge(copy: &World, stock: &str, print: &GeomPrint) -> Result<(), NotCopyable> {
    let lost = || NotCopyable::new(format!("the copy has no stock-source mark on {stock}"));
    let entity = model::find_by_name(copy, stock).ok_or_else(lost)?;
    let view = entity.entity_view(copy);
    let mut mark = view.try_get::<&StockSourceOnly>(Clone::clone).ok_or_else(lost)?;
    mark.incoming_stock_print = Some(*print);
    view.set(mark);
    Ok(())
}
