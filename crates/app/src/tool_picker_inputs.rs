//! Tool picker inputs and change signals over CamCraft's document records.

use std::sync::atomic::Ordering::Relaxed;

use flecs_ecs::core::WorldGet;
use flecs_ecs::prelude::*;

use crate::machine::{self, Kind};
use crate::schema::{MachineDef, Name, SetupDef, ToolDef};
use crate::tools::Tool;

pub use crate::schema::ToolPickerRevisions;

impl ToolPickerRevisions {
    /// Listen for changes from every writer, including undo and MCP. The
    /// observers are shared by all pickers in this document.
    #[must_use]
    pub fn of(world: &World) -> Self {
        if let Some(revisions) = world.try_get::<&Self>(Clone::clone) {
            return revisions;
        }
        let revisions = Self::default();
        world.set(revisions.clone());

        let tools = revisions.tools.clone();
        world
            .observer::<flecs::OnSet, (&Name, &ToolDef)>()
            .add_event(flecs::OnRemove)
            .each(move |_| {
                tools.fetch_add(1, Relaxed);
            });
        let machines = revisions.machines.clone();
        world
            .observer::<flecs::OnSet, &MachineDef>()
            .add_event(flecs::OnRemove)
            .each(move |_| {
                machines.fetch_add(1, Relaxed);
            });
        let machines = revisions.machines.clone();
        world
            .observer::<flecs::OnSet, &SetupDef>()
            .add_event(flecs::OnRemove)
            .each(move |_| {
                machines.fetch_add(1, Relaxed);
            });
        revisions
    }

    #[must_use]
    pub fn tools(&self) -> u64 {
        self.tools.load(Relaxed)
    }

    #[must_use]
    pub fn machines(&self) -> u64 {
        self.machines.load(Relaxed)
    }
}

/// Named document tools, in name order, with their entity for attachment reads.
#[must_use]
pub fn document_tools(world: &World) -> Vec<(String, Entity, Tool)> {
    let mut tools = Vec::new();
    world.each_entity::<(&Name, &ToolDef)>(|entity, (name, definition)| {
        tools.push((name.0.clone(), *entity, definition.tool.clone()));
    });
    tools.sort_by(|a, b| a.0.cmp(&b.0));
    tools
}

/// The distinct kinds of the document mount and the setups' own mounts.
/// The active setup cannot add a kind to this set: it uses one of these mounts.
#[must_use]
pub fn mounted_kinds(world: &World) -> Vec<Kind> {
    let document = world
        .try_get::<&MachineDef>(|mount| machine::kind(mount.machine.as_ref()))
        .unwrap_or(Kind::Mill);
    let mut kinds = vec![document];
    world.each::<&SetupDef>(|setup| {
        if let Some(mount) = &setup.machine {
            let kind = machine::kind(mount.machine.as_ref());
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
    });
    kinds.sort_by_key(|kind| *kind as u8);
    kinds
}
