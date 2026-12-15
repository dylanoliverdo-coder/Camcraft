//! Tool attachment metadata from CamCraft's document records.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use crate::schema::{ToolAssembly, ToolBody, ToolCutter};

/// The first separate record that a definition-only copy would omit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolAttachment {
    LinkedStack,
    DrawnCutter,
    LibraryHolder,
    DrawnHolder,
    ImportedBody,
}

/// Inspect attachment metadata without cloning geometry or component links.
#[must_use]
pub fn tool_attachment_of(world: &World, entity: &Entity) -> Option<ToolAttachment> {
    let view = entity.entity_view(world);
    if view.try_get::<&ToolAssembly>(|_| ()).is_some() {
        return Some(ToolAttachment::LinkedStack);
    }
    if view.try_get::<&ToolCutter>(|_| ()).is_some() {
        return Some(ToolAttachment::DrawnCutter);
    }
    view.try_get::<&ToolBody>(|body| {
        if body.library.is_some() {
            ToolAttachment::LibraryHolder
        } else if body.spun.is_some() {
            ToolAttachment::DrawnHolder
        } else {
            ToolAttachment::ImportedBody
        }
    })
}
