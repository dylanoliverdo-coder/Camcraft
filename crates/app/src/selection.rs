//! The user's selection as session view state (#6894): which named entities
//! the window has picked. It lives beside the document, not in it - never a
//! component of the world, never saved, never a history step. Provenance:
//! CamCraft's own command and view-state laws (AGENTS.md "Everything Is a
//! Command", ephemeral UI state); no outside source.
//!
//! The holder keeps entity ids. A flecs id carries a generation, so the id
//! of a deleted entity is never alive again, also when its slot is reused:
//! a stale pick drops out of every read and never names a different
//! object. Ids do not cross worlds; the owner clears the selection when it
//! installs a different world (open, new).

use flecs_ecs::prelude::{Entity, World};

use crate::model;

/// The picked entities, in pick order. Only [`crate::commands::SelectEntity`]
/// changes the picks; every read filters out entities that are gone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    picks: Vec<Entity>,
}

impl Selection {
    /// An empty selection.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Is `entity` picked and still alive in `world`?
    #[must_use]
    pub fn is_selected(&self, world: &World, entity: &Entity) -> bool {
        self.picks.contains(entity) && world.is_alive(*entity)
    }

    /// Names of the picked entities that still exist, in pick order.
    #[must_use]
    pub fn names(&self, world: &World) -> Vec<String> {
        self.picks
            .iter()
            .filter(|e| world.is_alive(**e))
            .filter_map(|e| model::name_of(world, e))
            .collect()
    }

    /// The first picked name that still exists.
    #[must_use]
    pub fn first_name(&self, world: &World) -> Option<String> {
        self.names(world).into_iter().next()
    }

    /// Nothing picked that still exists.
    #[must_use]
    pub fn is_empty(&self, world: &World) -> bool {
        self.names(world).is_empty()
    }

    /// Drop every pick: a different world was installed (open, new).
    pub fn clear(&mut self) {
        self.picks.clear();
    }

    /// Drop the picks whose entity is gone (a delete, an undo of a create).
    pub fn retain_live(&mut self, world: &World) {
        self.picks.retain(|e| world.is_alive(*e) && model::name_of(world, e).is_some());
    }

    /// Replace the picks with the entity named `name`; `None` or a name that
    /// is not in `world` leaves the selection empty. `true` when it picked.
    pub(crate) fn set(&mut self, world: &World, name: Option<&str>) -> bool {
        self.picks.clear();
        match name.and_then(|n| model::find_by_name(world, n)) {
            Some(entity) => {
                self.picks.push(entity);
                true
            }
            None => false,
        }
    }

    /// Add the entity named `name` to the picks; no change when `None`, not
    /// in `world` or already picked. `true` when it is picked afterwards.
    pub(crate) fn add(&mut self, world: &World, name: Option<&str>) -> bool {
        let Some(entity) = name.and_then(|n| model::find_by_name(world, n)) else {
            return false;
        };
        if !self.picks.contains(&entity) {
            self.picks.push(entity);
        }
        true
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
