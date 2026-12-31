//! SelectEntity: the selection change (AGENTS.md lists it explicitly).
//! Since #6894 the selection is session view state ([`Selection`]), not a
//! tag in the document world: the change writes the session's holder, makes
//! no history step and leaves the document clean. Provenance: CamCraft's own
//! command and view-state laws; no outside source.

use flecs_ecs::prelude::World;

use crate::selection::Selection;

pub struct SelectEntity {
    /// Entity to select by name; `None` clears the selection.
    target: Option<String>,
}

impl SelectEntity {
    #[must_use]
    pub fn new(target: Option<&str>) -> Self {
        SelectEntity { target: target.map(str::to_string) }
    }

    /// Make the target the whole selection of `selection`. A name that is
    /// not in `world` clears it, so no stale pick survives. `true` when the
    /// target was found.
    pub fn select(&self, world: &World, selection: &mut Selection) -> bool {
        selection.set(world, self.target.as_deref())
    }

    /// Add the target to `selection` (a multi-selection), keeping the
    /// picks it has. `None` or a name that is not in `world` changes
    /// nothing. `true` when the target was found.
    pub fn add_to(&self, world: &World, selection: &mut Selection) -> bool {
        selection.add(world, self.target.as_deref())
    }
}
