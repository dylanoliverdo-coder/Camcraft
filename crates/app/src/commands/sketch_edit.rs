//! MoveChainsToLayer and SplitSketch (#4581): move chains of a placed
//! DXF or SVG profile to another layer, and split a profile that holds
//! several parts into one profile for each part.
//!
//! Provenance: our own commands over this repo's sketch edits
//! (`camcraft_geometry::sketch_edit`); the pattern is `MoveSketch`'s and
//! `DeleteEntity`'s. The behaviour is the one the public SheetCam TNG
//! user manual describes. No vendor code or output was consulted.
//!
//! ## The laws these commands keep
//!
//! - **Everything is refused at construction.** An unknown name, a name
//!   that is no profile, a recipe profile (its outline and layer come
//!   from its recipe), and every refusal of the edit itself never reach
//!   the history, and the document does not change.
//! - **No geometry is dropped or moved.** The edit gives new drawings
//!   with the same primitives; the parts of a split lie where the
//!   profile lay.
//! - **Dependents read Stale, not wrong.** A chain's identity names its
//!   layer, so an operation that picked a moved chain, or the split
//!   profile, no longer finds its pick: its stamp differs, and generation
//!   refuses the pick by name until it is picked again.
//! - **`apply` and `invert` are pure writes**, keyed by name.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError, DeleteEntity};
use crate::geometry::sketch_chains::ChainId;
use crate::model;
use crate::schema::{Location, Sketch};
use crate::sketch;
use crate::sketch_edit;

/// The profile `name` for an edit, or the refusal.
fn editable(world: &World, name: &str) -> Result<(Location, Sketch), CommandError> {
    let entity = model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
    let Some(sketch) = sketch::sketch_of(world, &entity) else {
        return Err(CommandError::Invalid(format!("'{name}' is not a DXF profile")));
    };
    if sketch.recipe.is_some() {
        return Err(CommandError::Invalid(format!(
            "'{name}' is a recipe profile: its outline and its layer come from its recipe, so they are not edited"
        )));
    }
    Ok((model::transform_of(world, &entity).unwrap_or_default(), sketch))
}

pub struct MoveChainsToLayer {
    name: String,
    prev: Sketch,
    next: Sketch,
    moved: Vec<(ChainId, ChainId)>,
}

impl MoveChainsToLayer {
    /// Move `chains` of the profile `name` to `layer`; the layer is made
    /// when the profile does not have it. No chain: only the layer is made.
    pub fn new(world: &World, name: &str, chains: &[ChainId], layer: &str) -> Result<Self, CommandError> {
        let (_, prev) = editable(world, name)?;
        let edit = sketch_edit::move_chains(&prev.data, chains, layer)
            .map_err(|e| CommandError::Invalid(format!("DXF profile '{name}': {e}")))?;
        let next = Sketch { data: Arc::new(edit.data), ..prev.clone() };
        Ok(MoveChainsToLayer { name: name.to_owned(), prev, next, moved: edit.moved })
    }

    /// Each moved chain's identity before and after the move.
    #[must_use]
    pub fn moved(&self) -> &[(ChainId, ChainId)] {
        &self.moved
    }

    fn write(&self, world: &World, sketch: &Sketch) {
        if let Some((entity, _)) = sketch::find(world, &self.name) {
            entity.entity_view(world).set(sketch.clone());
        }
    }
}

impl Command for MoveChainsToLayer {
    fn apply(&self, world: &World) {
        self.write(world, &self.next);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.prev);
    }
}

pub struct SplitSketch {
    /// The profile that is split: removed on apply, restored on invert.
    whole: DeleteEntity,
    at: Location,
    parts: Vec<(String, Sketch)>,
}

impl SplitSketch {
    /// Split the profile `name` into one profile for each top-level
    /// closed loop with the loops inside it. The parts are named
    /// `<name> part 1`, `<name> part 2`, ... and join the same setup at the
    /// same placement.
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let (at, whole) = editable(world, name)?;
        let drawings = sketch_edit::split_parts(&whole.data)
            .map_err(|e| CommandError::Invalid(format!("DXF profile '{name}': {e}")))?;
        let mut parts = Vec::with_capacity(drawings.len());
        for (i, data) in drawings.into_iter().enumerate() {
            let stem = format!("{name} part {}", i + 1);
            let part = sketch::free_name(world, &stem).ok_or(CommandError::NameConflict(stem))?;
            parts.push((part, Sketch { setup: whole.setup.clone(), data: Arc::new(data), recipe: None }));
        }
        Ok(SplitSketch { whole: DeleteEntity::new(world, name)?, at, parts })
    }

    /// The names of the parts, in order.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|(name, _)| name.as_str())
    }
}

impl Command for SplitSketch {
    fn apply(&self, world: &World) {
        self.whole.apply(world);
        for (name, sketch) in &self.parts {
            if model::find_by_name(world, name).is_some() {
                continue; // already there (an idempotent redo path)
            }
            let entity = model::spawn(world, name);
            model::set_transform(world, &entity, self.at);
            entity.entity_view(world).set(sketch.clone());
        }
    }

    fn invert(&self, world: &World) {
        // Name-keyed, and only ever a profile: something else under a
        // part's name is not removed.
        for (name, _) in &self.parts {
            if let Some((entity, _)) = sketch::find(world, name) {
                model::remove(world, &entity);
            }
        }
        self.whole.invert(world);
    }
}
