//! Undoable create, rename and delete of shared geometries (#5985).
//!
//! Provenance: our own document model (design note 5985, accepted 7 Dec 2026).
//!
//! Slice 1 of #5985: a geometry is a named pick list. No operation links to
//! one yet, so a delete has no users to refuse or detach.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation::types::GeoSel;
use crate::schema::GeometryDef;
use crate::shared_geometry;

/// The checked label: trimmed, printable, and not the key or label of any
/// other row. `own_key` is the geometry being named. A model group label
/// may equal a geometry label: the two are separate Browser sections.
fn label(world: &World, own_key: &str, input: &str) -> Result<String, CommandError> {
    let label = input.trim();
    if !shared_geometry::is_valid_label(label) {
        return Err(CommandError::Invalid(format!(
            "a geometry name must be 1-{} printable characters",
            shared_geometry::MAX_LABEL_CHARS
        )));
    }
    let key_taken = model::named_entities(world)
        .iter()
        .any(|(key, _)| key != own_key && key == label);
    let label_taken = shared_geometry::geometries(world)
        .iter()
        .any(|(key, def)| key != own_key && def.label == label);
    if key_taken || label_taken {
        return Err(CommandError::NameConflict(label.to_owned()));
    }
    Ok(label.to_owned())
}

/// The picks as a geometry stores them: at least one, each resolving now
/// (the check of `SetOperationGeometry`), exact repeats dropped in order.
fn checked_picks(world: &World, items: &[GeoSel]) -> Result<Vec<GeoSel>, CommandError> {
    if items.is_empty() {
        return Err(CommandError::Invalid(
            "a geometry needs at least one picked feature".into(),
        ));
    }
    let mut picks: Vec<GeoSel> = Vec::with_capacity(items.len());
    for item in items {
        if picks.contains(item) {
            continue;
        }
        super::operation::valid_pick(world, item)?;
        picks.push(item.clone());
    }
    Ok(picks)
}

fn not_a_geometry(key: &str) -> CommandError {
    CommandError::Invalid(format!("'{key}' is not a geometry"))
}

/// Create one geometry from a pick list.
pub struct CreateGeometry {
    key: String,
    def: GeometryDef,
}

impl CreateGeometry {
    /// `input_label` `None` names the geometry by its new key.
    pub fn new(
        world: &World,
        input_label: Option<&str>,
        items: &[GeoSel],
    ) -> Result<Self, CommandError> {
        let key = shared_geometry::next_geometry_key(world)
            .ok_or_else(|| CommandError::Invalid("no free geometry key".into()))?;
        let label = label(world, &key, input_label.unwrap_or(&key))?;
        let items = checked_picks(world, items)?;
        let order = match shared_geometry::geometries(world)
            .iter()
            .map(|(_, def)| def.order)
            .max()
        {
            Some(last) => last
                .checked_add(1)
                .ok_or_else(|| CommandError::Invalid("no free geometry order".into()))?,
            None => 0,
        };
        Ok(Self {
            key,
            def: GeometryDef {
                label,
                order,
                items,
            },
        })
    }

    /// The allocated stable key.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.key
    }
}

impl Command for CreateGeometry {
    fn apply(&self, world: &World) {
        let entity =
            model::find_by_name(world, &self.key).unwrap_or_else(|| model::spawn(world, &self.key));
        entity.entity_view(world).set(self.def.clone());
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            model::remove(world, &entity);
        }
    }
}

/// Rename a geometry. The key, and so every future reference, stays.
pub struct RenameGeometry {
    key: String,
    before: GeometryDef,
    after: GeometryDef,
}

impl RenameGeometry {
    pub fn new(world: &World, key: &str, input: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, key)
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let before =
            shared_geometry::definition_of(world, &entity).ok_or_else(|| not_a_geometry(key))?;
        let after = GeometryDef {
            label: label(world, key, input)?,
            ..before.clone()
        };
        if after == before {
            return Err(CommandError::Invalid(format!(
                "geometry '{key}' already has that name"
            )));
        }
        Ok(Self {
            key: key.to_owned(),
            before,
            after,
        })
    }
}

impl Command for RenameGeometry {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            entity.entity_view(world).set(self.after.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            entity.entity_view(world).set(self.before.clone());
        }
    }
}

/// Delete a geometry. Its picks name models; no model is touched.
pub struct DeleteGeometry {
    key: String,
    def: GeometryDef,
}

impl DeleteGeometry {
    pub fn new(world: &World, key: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, key)
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let def =
            shared_geometry::definition_of(world, &entity).ok_or_else(|| not_a_geometry(key))?;
        Ok(Self {
            key: key.to_owned(),
            def,
        })
    }
}

impl Command for DeleteGeometry {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            model::remove(world, &entity);
        }
    }

    fn invert(&self, world: &World) {
        let entity =
            model::find_by_name(world, &self.key).unwrap_or_else(|| model::spawn(world, &self.key));
        entity.entity_view(world).set(self.def.clone());
    }
}
