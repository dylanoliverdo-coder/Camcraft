//! `ActivateSetup`: switch the active setup cursor (extracted from `setup.rs`).
//!
//! Provenance: our own command over the repository's setup schema.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::setup;

/// Choose the ACTIVE setup: where new operations and new furniture
/// join. Inert for every stamp - this command moves a cursor, not geometry.
pub struct ActivateSetup {
    name: Option<String>,
    prev: Option<String>,
}

impl ActivateSetup {
    pub fn new(world: &World, name: Option<&str>) -> Result<Self, CommandError> {
        if let Some(n) = name
            && !setup::exists(world, n)
        {
            return Err(CommandError::NotFound(n.to_string()));
        }
        Ok(ActivateSetup {
            name: name.map(str::to_string),
            prev: setup::active(world),
        })
    }
}

impl Command for ActivateSetup {
    fn apply(&self, world: &World) {
        setup::set_active(world, self.name.clone());
    }

    fn invert(&self, world: &World) {
        setup::set_active(world, self.prev.clone());
    }
}
