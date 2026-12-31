//! DuplicateModel (#5127): copy one ordinary part model into a new named
//! entity, snapshotting every persistent model record for exact undo/redo.
//! Provenance: CamCraft's own command and model-state laws; no vendor material
//! consulted.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::geometry::Triangle;
use crate::geometry::brep_faces::BrepFaces;
use crate::geometry::source_faces::SourceFaces;
use crate::model;
use crate::schema::{FidelityVouched, Location, ModelSource};

const NAME_TRIES: u32 = 10_000;

/// One ordinary part copied at construction time, in one undo step.
pub struct DuplicateModel {
    source: String,
    name: String,
    location: Location,
    facets: Option<Arc<[Triangle]>>,
    coarse_mm: Option<f64>,
    file_tolerance: bool,
    coarse_cause: crate::schema::CoarseCause,
    facet_budget: Option<u64>,
    hole: Option<String>,
    step_source: Option<String>,
    /// #6374: the copy has the same B-rep, so it has the same finds.
    threads: Option<crate::modeled_threads::Copied>,
    model_source: Option<ModelSource>,
    source_faces: Option<Arc<SourceFaces>>,
    brep_faces: Option<Arc<BrepFaces>>,
    solids: Vec<std::ops::Range<usize>>,
    vouch: Option<FidelityVouched>,
}

impl DuplicateModel {
    /// Refuse by name before history: the source must be an ordinary
    /// part model, and a stated name must be usable and free.
    pub fn new(world: &World, source: &str, new_name: Option<&str>) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, source) else {
            return Err(CommandError::NotFound(source.to_string()));
        };
        if !model::is_model(world, &entity) || model::is_fixture(world, &entity) {
            return Err(CommandError::Invalid(format!(
                "'{source}' is not an ordinary part model"
            )));
        }
        let name = match new_name {
            Some(name) => checked_name(world, name)?,
            None => free_name(world, source)?,
        };
        Ok(Self {
            source: source.to_string(),
            name,
            location: model::transform_of(world, &entity).unwrap_or_default(),
            facets: model::facets_of(world, &entity),
            coarse_mm: crate::model_fidelity::chord_of(world, &entity),
            file_tolerance: crate::model_fidelity::file_tolerance_of(world, &entity),
            coarse_cause: crate::model_fidelity::cause_of(world, &entity),
            facet_budget: crate::model_fidelity::budget_of(world, &entity),
            hole: crate::mesh_open::hole_of(world, &entity),
            step_source: crate::step_source::of(world, &entity),
            threads: crate::modeled_threads::copied(world, &entity),
            model_source: crate::model_source::of(world, &entity),
            source_faces: crate::source_faces::of(world, &entity),
            brep_faces: crate::brep_faces::of(world, &entity),
            solids: crate::mesh_solids::of(world, &entity),
            // Only a live vouch speaks for these facet bytes. A copied
            // record names the copy's first revision, not the source's.
            vouch: crate::model_vouch::by_of(world, &entity)
                .map(|by| FidelityVouched { by, rev: 1 }),
        })
    }

    /// The source name.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The allocated or explicitly stated copy name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

fn checked_name(world: &World, name: &str) -> Result<String, CommandError> {
    if name.trim().is_empty() {
        return Err(CommandError::Invalid(
            "model copy name must not be empty".to_string(),
        ));
    }
    if let Some(error) = super::tool::reserved(world, name) {
        return Err(error);
    }
    if !model::name_is_free(world, name) {
        return Err(CommandError::NameConflict(name.to_string()));
    }
    Ok(name.to_string())
}

fn free_name(world: &World, source: &str) -> Result<String, CommandError> {
    let stem = strip_counter(source);
    (2..NAME_TRIES)
        .map(|n| format!("{stem} ({n})"))
        .find(|name| {
            model::name_is_free(world, name) && super::tool::reserved(world, name).is_none()
        })
        .ok_or_else(|| {
            CommandError::Invalid(format!(
                "cannot duplicate model '{source}': no free name for the copy"
            ))
        })
}

fn strip_counter(name: &str) -> &str {
    let Some(body) = name.strip_suffix(')') else {
        return name;
    };
    match body.rsplit_once(" (") {
        Some((stem, number))
            if !stem.is_empty()
                && !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            stem
        }
        _ => name,
    }
}

impl Command for DuplicateModel {
    fn apply(&self, world: &World) {
        if model::find_by_name(world, &self.name).is_some() {
            return;
        }
        let entity = model::spawn(world, &self.name);
        // This is a stored pose being restored, not a new user input.
        // Re-normalizing a valid quaternion can change its stored bits.
        entity.entity_view(world).set(self.location);
        if let Some(facets) = &self.facets {
            model::set_facets(world, &entity, Arc::clone(facets));
        }
        model::set_rev(world, &entity, 1);
        crate::mesh_solids::set(world, &entity, &self.solids);
        crate::model_fidelity::set_with_reason(world, &entity, self.coarse_mm, self.file_tolerance, self.coarse_cause);
        crate::model_fidelity::set_budget(world, &entity, self.facet_budget);
        crate::mesh_open::set(world, &entity, self.hole.as_deref());
        crate::step_source::set(world, &entity, self.step_source.as_deref());
        crate::modeled_threads::put_copied(world, &entity, self.threads.as_ref());
        crate::model_source::set(world, &entity, self.model_source.as_ref());
        crate::source_faces::set(world, &entity, self.source_faces.as_ref());
        crate::brep_faces::set(world, &entity, self.brep_faces.as_ref());
        crate::model_vouch::set(world, &entity, self.vouch.clone());
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::strip_counter;

    #[test]
    fn the_stem_drops_only_a_numeric_counter() {
        assert_eq!(strip_counter("Part (2)"), "Part");
        assert_eq!(strip_counter("Part (12)"), "Part");
        assert_eq!(strip_counter("Part (a)"), "Part (a)");
        assert_eq!(strip_counter("Part ()"), "Part ()");
        assert_eq!(strip_counter("(3)"), "(3)");
        assert_eq!(strip_counter("Part"), "Part");
    }
}
