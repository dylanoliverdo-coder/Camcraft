//! The stored record of a failed generation (#4480): why the last
//! generation of an operation failed, and the stamp of the inputs that it
//! read. The record applies only while the live inputs still have that
//! stamp, so an edit gives the operation its normal state again. Writing
//! the record also clears the stored success stamp of the old cache, so
//! that cache never reads current again (not after an edit back, not in
//! a reader that ignores the record): only a successful generation, or
//! an undo of the record, gives it a current stamp.
//! The component itself (`GenFailure`) is declared in `crate::schema`
//! with the other schema components, and re-exported here.
//! Provenance: our own domain model (design note of #4480); no HSMWorks
//! material involved.

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Entity, World};

pub use crate::schema::GenFailure;

/// The failure record of `entity`, if one is stored (applying or not).
#[must_use]
pub fn failure_of(world: &World, entity: &Entity) -> Option<GenFailure> {
    entity.entity_view(world).try_get::<&GenFailure>(Clone::clone)
}

/// The count of edge stretches that the stored path of `entity` skipped
/// as out of reach (#5942): 0 without a path. More than 0 marks a path
/// that is correct but incomplete.
#[must_use]
pub fn skipped_of(world: &World, entity: &Entity) -> u32 {
    entity.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| t.path.skipped).unwrap_or(0)
}
