//! Named pick lists of the document that operations can share (#5985).
//!
//! Provenance: our own document model (design note 5985, accepted 7 Dec 2026).

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::schema::GeometryDef;

/// The stable key prefix: a geometry is `Geometry1`, `Geometry2`, ...
pub const KEY_PREFIX: &str = "Geometry";

/// The longest label, in characters.
pub const MAX_LABEL_CHARS: usize = 120;

/// The geometry definition on `entity`, if it is a geometry.
#[must_use]
pub fn definition_of(world: &World, entity: &Entity) -> Option<GeometryDef> {
    entity
        .entity_view(world)
        .try_get::<&GeometryDef>(Clone::clone)
}

/// Is this entity a shared geometry?
#[must_use]
pub fn is_geometry(world: &World, entity: &Entity) -> bool {
    definition_of(world, entity).is_some()
}

/// Every geometry, by stored display order and then stable key.
#[must_use]
pub fn geometries(world: &World) -> Vec<(String, GeometryDef)> {
    let mut rows: Vec<(String, GeometryDef)> = model::named_entities(world)
        .into_iter()
        .filter_map(|(key, entity)| definition_of(world, &entity).map(|def| (key, def)))
        .collect();
    rows.sort_by(|(a_key, a), (b_key, b)| a.order.cmp(&b.order).then_with(|| a_key.cmp(b_key)));
    rows
}

/// The definition of one geometry key.
#[must_use]
pub fn geometry(world: &World, key: &str) -> Option<GeometryDef> {
    let entity = model::find_by_name(world, key)?;
    definition_of(world, &entity)
}

/// The next free `GeometryN` stable key.
#[must_use]
pub fn next_geometry_key(world: &World) -> Option<String> {
    (1..=u32::MAX)
        .map(|n| format!("{KEY_PREFIX}{n}"))
        .find(|key| model::name_is_free(world, key))
}

/// A key in its one canonical form: `GeometryN`, N from 1, no leading zero.
#[must_use]
pub fn is_canonical_key(key: &str) -> bool {
    let Some(number) = key.strip_prefix(KEY_PREFIX) else {
        return false;
    };
    let Ok(number) = number.parse::<u32>() else {
        return false;
    };
    number != 0 && key == format!("{KEY_PREFIX}{number}")
}

/// A label as stored: trimmed, 1 to 120 characters, no control character.
#[must_use]
pub fn is_valid_label(label: &str) -> bool {
    label.trim() == label
        && !label.is_empty()
        && label.chars().count() <= MAX_LABEL_CHARS
        && !label.chars().any(char::is_control)
}
