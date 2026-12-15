//! Persistent Browser groups over existing model entities (#4596).
//!
//! Provenance: our own document model; grouping is ordinary UI organisation.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::schema::ModelGroupDef;

/// The group definition on `entity`, if it is a model group.
#[must_use]
pub fn definition_of(world: &World, entity: &Entity) -> Option<ModelGroupDef> {
    entity
        .entity_view(world)
        .try_get::<&ModelGroupDef>(Clone::clone)
}

/// Is this entity a persistent model group?
#[must_use]
pub fn is_group(world: &World, entity: &Entity) -> bool {
    definition_of(world, entity).is_some()
}

/// Every model group, by stored display order and then stable key.
#[must_use]
pub fn groups(world: &World) -> Vec<(String, ModelGroupDef)> {
    let mut rows: Vec<(String, ModelGroupDef)> = model::named_entities(world)
        .into_iter()
        .filter_map(|(key, entity)| definition_of(world, &entity).map(|def| (key, def)))
        .collect();
    rows.sort_by(|(a_key, a), (b_key, b)| a.order.cmp(&b.order).then_with(|| a_key.cmp(b_key)));
    rows
}

/// The one group that owns `model`, if any.
#[must_use]
pub fn group_of_model(world: &World, model: &str) -> Option<(String, ModelGroupDef)> {
    groups(world)
        .into_iter()
        .find(|(_, def)| def.members.iter().any(|name| name == model))
}

/// The user-facing label of one group key.
#[must_use]
pub fn group_label(world: &World, key: &str) -> Option<String> {
    let entity = model::find_by_name(world, key)?;
    definition_of(world, &entity).map(|def| def.label)
}

/// The stored member order for one group key.
#[must_use]
pub fn group_members(world: &World, key: &str) -> Option<Vec<String>> {
    let entity = model::find_by_name(world, key)?;
    definition_of(world, &entity).map(|def| def.members)
}

/// A group can hold an ordinary part model, but never a fixture or a
/// named CAM/document row.
#[must_use]
pub fn groupable_model(world: &World, name: &str) -> bool {
    model::find_by_name(world, name)
        .is_some_and(|entity| model::is_model(world, &entity) && !model::is_fixture(world, &entity))
}

/// The next free `ModelGroupN` stable key.
#[must_use]
pub fn next_group_key(world: &World) -> Option<String> {
    (1..=u32::MAX)
        .map(|n| format!("ModelGroup{n}"))
        .find(|key| model::name_is_free(world, key))
}

/// The stored index of `member` in `group`.
#[must_use]
pub fn member_order(world: &World, group: &str, member: &str) -> Option<usize> {
    group_members(world, group)?
        .iter()
        .position(|name| name == member)
}
