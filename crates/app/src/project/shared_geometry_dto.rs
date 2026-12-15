//! File mirror and validation for shared geometries (#5985).
//! Provenance: our own project format (design note 5985, accepted 7 Dec 2026).
//!
//! A geometry is an entity of kind `geometry` with a label, a display order
//! and its picks. A file without one keeps its old byte shape and version;
//! a file with one steps to [`SHARED_GEOMETRY_PROJECT_VERSION`], so an older
//! reader refuses it by version instead of failing on the unknown kind.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::schema::GeometryDef;
use crate::shared_geometry;

/// v96 (#5985), conditional: the document holds a shared geometry (an
/// entity of kind `geometry`). Older readers must refuse these files with a
/// version refusal, not fail on the unknown kind. Files without a geometry
/// keep the version they had. A geometry file has the current
/// PROJECT_VERSION shape plus the geometry rows, and may also hold the v89,
/// v90, v91, v93, v94 and v95 records (`apply.rs`). The step stands above
/// v95 so that each reader of an earlier step refuses a geometry file.
pub const SHARED_GEOMETRY_PROJECT_VERSION: u32 = 96;
const _: () = assert!(
    SHARED_GEOMETRY_PROJECT_VERSION > COARSE_CAUSE_PROJECT_VERSION
        && SHARED_GEOMETRY_PROJECT_VERSION > PREDRILLED_ONLY_PROJECT_VERSION
        && SHARED_GEOMETRY_PROJECT_VERSION > RETRACT_FEED_PROJECT_VERSION
        && SHARED_GEOMETRY_PROJECT_VERSION > MODEL_GROUP_PROJECT_VERSION
        && SHARED_GEOMETRY_PROJECT_VERSION > CONTOUR_FINISH_PROJECT_VERSION
        && SHARED_GEOMETRY_PROJECT_VERSION > TRUNNION_MOUNT_PROJECT_VERSION,
    "the shared geometry step of #5985 must stand above every other conditional step"
);
// v96 is not the next ladder number. If PROJECT_VERSION moves, a v96 file
// (the v88 shape plus the rows) would read as the new version and skip its
// migrations. Stop the build so that a person maps v96 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v96 (#5985) reads as the v88 shape: map the shared geometry step again when PROJECT_VERSION moves"
);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SharedGeometryDto {
    pub label: String,
    pub order: u32,
    pub items: Vec<GeoSelDto>,
}

/// Collect a geometry payload, `None` on every other entity.
pub(super) fn collect(world: &World, entity: &flecs_ecs::prelude::Entity) -> Option<SharedGeometryDto> {
    shared_geometry::definition_of(world, entity).map(|def| SharedGeometryDto {
        label: def.label,
        order: def.order,
        items: super::area::sel_dto(&def.items),
    })
}

/// Does the file hold a geometry row (the version step)?
pub(super) fn holds_geometry(entities: &[EntityDto]) -> bool {
    entities
        .iter()
        .any(|entity| matches!(entity.kind, Some(EntityKind::Geometry)))
}

/// The only keys a geometry row may write (allow-list). Every other
/// `EntityDto` field skips its key at its default, so a field that a
/// later change adds is refused here without being named.
const GEOMETRY_ROW_KEYS: [&str; 5] = ["name", "translation", "rotation", "kind", "geometry"];

/// The first key of the row outside `GEOMETRY_ROW_KEYS`, if any. A row
/// that cannot be written out is treated as foreign too.
fn foreign_payload_key(dto: &EntityDto) -> Option<String> {
    match serde_json::to_value(dto) {
        Ok(serde_json::Value::Object(map)) => map
            .keys()
            .find(|key| !GEOMETRY_ROW_KEYS.contains(&key.as_str()))
            .cloned(),
        _ => Some(String::from("<unreadable row>")),
    }
}

/// Validate one row: a geometry row's shape, and no geometry record on
/// any other kind.
fn validate(dto: &EntityDto, kind: EntityKind) -> Result<(), ProjectError> {
    let is_geometry = matches!(kind, EntityKind::Geometry);
    if dto.geometry.is_some() != is_geometry {
        return Err(corrupt(format!(
            "'{}' {}",
            dto.name,
            if is_geometry {
                "is a geometry without its geometry record"
            } else {
                "carries a geometry record but is not a geometry"
            }
        )));
    }
    let Some(geometry) = &dto.geometry else {
        return Ok(());
    };
    if !shared_geometry::is_canonical_key(&dto.name) {
        return Err(corrupt(format!(
            "'{}' is not a canonical GeometryN stable key",
            dto.name
        )));
    }
    if foreign_payload_key(dto).is_some() {
        return Err(corrupt(format!(
            "'{}' is a geometry, not a model or another document kind",
            dto.name
        )));
    }
    if dto.translation != [0.0, 0.0, 0.0] || dto.rotation != identity_rotation() {
        return Err(corrupt(format!(
            "'{}' is a geometry with a non-identity transform",
            dto.name
        )));
    }
    if !shared_geometry::is_valid_label(&geometry.label) {
        return Err(corrupt(format!(
            "geometry '{}' has a label that is not 1-{} printable characters",
            dto.name,
            shared_geometry::MAX_LABEL_CHARS
        )));
    }
    if geometry.items.is_empty() {
        return Err(corrupt(format!("geometry '{}' has no picks", dto.name)));
    }
    for (index, item) in geometry.items.iter().enumerate() {
        if item.entity.is_empty() {
            return Err(corrupt(format!(
                "geometry '{}' has a pick that names no entity",
                dto.name
            )));
        }
        if geometry.items[..index].contains(item) {
            return Err(corrupt(format!(
                "geometry '{}' names the same pick twice",
                dto.name
            )));
        }
    }
    Ok(())
}

/// Validate keys, labels and orders over the complete file before the
/// first world write (load) or the write of the file (save).
/// Each row's shape is checked here too, so `validate.rs` needs no call.
pub(super) fn validate_all(entities: &[EntityDto]) -> Result<(), ProjectError> {
    for dto in entities {
        validate(dto, dto.kind.unwrap_or(EntityKind::Model))?;
    }
    let mut rows = HashMap::<&str, usize>::new();
    for entity in entities {
        *rows.entry(entity.name.as_str()).or_default() += 1;
    }
    let mut labels = HashMap::<&str, &str>::new();
    let mut orders = HashMap::<u32, &str>::new();
    for dto in entities {
        let Some(geometry) = &dto.geometry else {
            continue;
        };
        if rows.get(dto.name.as_str()).is_some_and(|n| *n != 1) {
            return Err(corrupt(format!(
                "geometry stable key '{}' is duplicated in the file",
                dto.name
            )));
        }
        if let Some(other) = labels.insert(geometry.label.as_str(), dto.name.as_str()) {
            return Err(corrupt(format!(
                "geometries '{other}' and '{}' share the label '{}'",
                dto.name, geometry.label
            )));
        }
        if geometry.label != dto.name && rows.contains_key(geometry.label.as_str()) {
            return Err(corrupt(format!(
                "geometry '{}' uses stable key '{}' as its label",
                dto.name, geometry.label
            )));
        }
        if let Some(other) = orders.insert(geometry.order, dto.name.as_str()) {
            return Err(corrupt(format!(
                "geometries '{other}' and '{}' share display order {}",
                dto.name, geometry.order
            )));
        }
    }
    Ok(())
}

/// Land a geometry row after all file checks passed.
pub(super) fn apply(
    world: &World,
    entity: &flecs_ecs::prelude::Entity,
    dto: Option<SharedGeometryDto>,
) -> Result<(), ProjectError> {
    let geometry = dto.ok_or_else(|| corrupt("geometry entity without its geometry record"))?;
    entity.entity_view(world).set(GeometryDef {
        label: geometry.label,
        order: geometry.order,
        items: super::area::sel_of(&geometry.items),
    });
    Ok(())
}
