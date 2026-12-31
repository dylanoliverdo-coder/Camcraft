//! SetStock: define or replace the setup's raw-material solid.
//!
//! Parameters are validated and the mesh is resolved at construction, so
//! undo/redo replays a finished world write and malformed stock never enters
//! the history (AGENTS.md: validate early). Stock is stored as parameters on
//! the `StockDef` component; the mirrored `Facets` keep render and pick
//! free of stock-specific paths.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::geometry::{Triangle, normalize_quat};
use crate::model;
use crate::schema::{Facets, GeoSig, Location, Revision, StockDef};
use crate::stock::{self, MAX_STOCK_DIM, StockShape};

pub struct SetStock {
    /// The stock entity resolved at construction. Undo replays against
    /// this name regardless of the active setup.
    stock_name: String,
    shape: StockShape,
    location: Location,
    facets: std::sync::Arc<[Triangle]>,
    /// The copied model's chord error when it was imported coarser than
    /// promised (#1056): the copy holds the same facets, so it carries
    /// the flag itself and keeps it when the model is deleted or renamed.
    coarse_mm: Option<f64>,
    file_tolerance: bool,
    coarse_cause: crate::schema::CoarseCause,
    /// #1700: the copied model's hole when it was imported incomplete
    /// (`mesh_open`), carried beside the sentinel for the same reason.
    hole: Option<String>,
    /// The stock is a proposal of the window that nobody confirmed
    /// (`stock_proposal`). Off for each stock that a person states.
    proposed: bool,
    /// Stock's state before this command; `None` means the command creates
    /// the stock entity, so its inverse removes it.
    prev: Option<Prev>,
    /// #1094: any new stock - another shape, or the same model again -
    /// drops the raw-stock-only mark; only undo brings it back.
    marks: super::stock_source_only::MarkDrops,
    /// #8281: each WCS anchored on a point of this stock goes to the same
    /// point of the new box, in this one undo step.
    follow: super::wcs_follow_stock::WcsFollow,
}

/// The stock's prior state, including its saved geometry revision.
struct Prev {
    shape: StockShape,
    location: Option<Location>,
    facets: Option<std::sync::Arc<[Triangle]>>,
    revision: Option<Revision>,
    coarse_mm: Option<f64>,
    hole: Option<String>,
    file_tolerance: bool,
    coarse_cause: crate::schema::CoarseCause,
    proposed: bool,
    copied: bool,
}

impl SetStock {
    /// #8281: the WCS origins this stock change moves with it, and the
    /// anchored ones it leaves.
    #[must_use]
    pub fn origin_follow(&self) -> &super::wcs_follow_stock::WcsFollow {
        &self.follow
    }

    /// #8281: the same change, but an origin it would move along Z stays
    /// and drops its anchor (`face_to_size`: program Z keeps its meaning).
    pub(super) fn holding_program_z(mut self, world: &World) -> Result<Self, CommandError> {
        self.follow = self.follow.holding_program_z(world)?;
        Ok(self)
    }

    /// This stock as a proposal: no operation generates from it until a
    /// `SetStock` without the mark states the stock.
    #[must_use]
    pub(crate) fn into_proposal(self) -> Self {
        Self { proposed: true, ..self }
    }

    /// Validates against the world now. `location` places the stock; for
    /// `FromModel`, an identity `location` means "adopt the source's
    /// placement" so the copy sits exactly on the model it came from.
    pub fn new(world: &World, shape: StockShape, location: Location) -> Result<Self, CommandError> {
        let active = crate::setup::active(world);
        let stock_name = crate::setup::stock_entity_name(world, active.as_deref());
        Self::prepare(world, stock_name, active.as_deref(), shape, location, false)
    }

    /// The stock of the setup that `declared` names, not of the active one,
    /// for a proposal that follows the parts. #8281: a proposal always goes to
    /// the parts, so where the WCS refuses to go along (a rotary pivot pushed
    /// out of range) the origins stay, and the window says so.
    pub(crate) fn for_declared(world: &World, declared: Option<&str>, shape: StockShape, location: Location) -> Result<Self, CommandError> {
        let setup = crate::setup::effective(world, declared);
        let stock_name = crate::setup::stock_entity_name(world, declared);
        Self::prepare(world, stock_name, setup.as_deref(), shape, location, true)
    }

    /// Prepare block stock for a setup that has not been created yet.
    pub(super) fn for_planned_block(
        world: &World,
        stock_name: &str,
        [dx, dy, dz]: [f64; 3],
        location: Location,
    ) -> Result<Self, CommandError> {
        Self::prepare(
            world,
            stock_name.to_owned(),
            None,
            StockShape::Box { dx, dy, dz },
            location,
            false,
        )
    }

    fn prepare(
        world: &World,
        stock_name: String,
        setup: Option<&str>,
        shape: StockShape,
        location: Location,
        goes_to_parts: bool,
    ) -> Result<Self, CommandError> {
        if model::find_by_name(world, &stock_name).is_none()
            && !model::name_is_free(world, &stock_name)
        {
            return Err(CommandError::NameConflict(stock_name));
        }
        if !shape.is_sane() {
            return Err(CommandError::Invalid(format!(
                "stock parameters must be finite and positive: {shape:?}"
            )));
        }
        if !shape.is_bounded() {
            let u = crate::units::of(world);
            return Err(CommandError::Invalid(format!(
                "stock dimensions exceed {} {}",
                crate::units::len(MAX_STOCK_DIM, u, 0),
                u.suffix()
            )));
        }
        let mut location = location;
        location.rot = normalize_quat(location.rot)
            .ok_or_else(|| CommandError::Invalid("stock rotation is not a quaternion".into()))?;
        if !location.pos.is_finite() {
            return Err(CommandError::Invalid("stock placement must be finite".into()));
        }

        let (coarse_mm, hole) = match &shape {
            StockShape::FromModel { source } => (
                crate::model_fidelity::chord_behind(world, source),
                crate::mesh_open::hole_behind(world, source),
            ),
            _ => (None, None),
        };
        let (file_tolerance, coarse_cause) = match &shape {
            StockShape::FromModel { source } => (
                crate::model_fidelity::file_tolerance_behind(world, source),
                crate::model_fidelity::cause_behind(world, source),
            ),
            _ => (false, crate::schema::CoarseCause::General),
        };
        let facets = match &shape {
            StockShape::FromModel { source } => {
                if *source == stock_name {
                    return Err(CommandError::Invalid(
                        "stock cannot be made from itself".into(),
                    ));
                }
                let Some(entity) = model::find_by_name(world, source) else {
                    return Err(CommandError::NotFound(source.clone()));
                };
                if model::is_wcs(world, &entity) {
                    return Err(CommandError::Invalid(format!(
                        "'{source}' is a work offset, not a solid"
                    )));
                }
                let tris = model::facets_of(world, &entity)
                    .filter(|f| !f.is_empty())
                    .ok_or_else(|| {
                        CommandError::Invalid(format!("'{source}' has no geometry for stock"))
                    })?;
                if location == Location::default() {
                    // Copy the source's placement too: same facets, same spot -
                    // the spot the setup holds it at (#326's part alignment).
                    location = crate::setup_align::pose_in(world, &entity, setup)
                        .unwrap_or_default();
                }
                tris
            }
            other => stock::stock_mesh(other)
                .ok_or_else(|| CommandError::Invalid("stock meshing failed".into()))?
                .into(),
        };

        let prev = match model::find_by_name(world, &stock_name) {
            Some(entity) => {
                let prev_shape = model::stock_def_of(world, &entity).ok_or_else(|| {
                    CommandError::Invalid(format!(
                        "an entity named '{stock_name}' exists but is not stock"
                    ))
                })?;
                Some(Prev {
                    shape: prev_shape,
                    location: model::transform_of(world, &entity),
                    facets: model::facets_of(world, &entity),
                    revision: entity.entity_view(world).try_get::<&Revision>(|r| *r),
                    coarse_mm: crate::model_fidelity::chord_of(world, &entity),
                    hole: crate::mesh_open::hole_of(world, &entity),
                    file_tolerance: crate::model_fidelity::file_tolerance_of(world, &entity),
                    coarse_cause: crate::model_fidelity::cause_of(world, &entity),
                    proposed: crate::stock_proposal::is_proposed(world, &entity),
                    copied: entity
                        .entity_view(world)
                        .has(crate::schema::CopiedStock),
                })
            }
            None => None,
        };
        let changed = [(stock_name.as_str(), &facets[..], location)];
        let follow = if goes_to_parts {
            super::wcs_follow_stock::WcsFollow::of(world, changed).unwrap_or_default()
        } else {
            super::wcs_follow_stock::WcsFollow::of(world, changed)?
        };
        Ok(SetStock {
            follow,
            marks: super::stock_source_only::MarkDrops::of_stock(world, &stock_name),
            stock_name,
            shape,
            location,
            facets,
            coarse_mm,
            file_tolerance,
            coarse_cause,
            hole,
            proposed: false,
            prev,
        })
    }
}

impl Command for SetStock {
    fn apply(&self, world: &World) {
        // Pure world write from stored fields: idempotent under redo.
        let entity = match model::find_by_name(world, &self.stock_name) {
            Some(entity) => entity,
            None => model::spawn(world, &self.stock_name),
        };
        model::set_transform(world, &entity, self.location);
        model::set_facets(world, &entity, self.facets.clone());
        entity.entity_view(world).remove(world.component::<GeoSig>());
        crate::model_fidelity::set_with_reason(world, &entity, self.coarse_mm, self.file_tolerance, self.coarse_cause);
        crate::mesh_open::set(world, &entity, self.hole.as_deref());
        entity
            .entity_view(world)
            .set(StockDef { shape: self.shape.clone() });
        crate::stock_proposal::land_entity(world, &entity, self.proposed);
        entity
            .entity_view(world)
            .remove(world.component::<crate::schema::CopiedStock>());
        self.marks.write(world, true);
        self.follow.apply(world);
    }

    fn invert(&self, world: &World) {
        self.follow.invert(world);
        let Some(entity) = model::find_by_name(world, &self.stock_name) else {
            return; // already undone (idempotent undo path)
        };
        match &self.prev {
            Some(prev) => {
                let view = entity.entity_view(world);
                match prev.location {
                    Some(location) => {
                        view.set(location);
                    }
                    None => {
                        view.remove(world.component::<Location>());
                    }
                }
                match &prev.facets {
                    Some(facets) => model::set_facets(world, &entity, facets.clone()),
                    None => {
                        view.remove(world.component::<Facets>());
                    }
                }
                match prev.revision {
                    Some(revision) => model::set_rev(world, &entity, revision.0),
                    None => {
                        view.remove(world.component::<Revision>());
                    }
                }
                view.remove(world.component::<GeoSig>());
                crate::model_fidelity::set_with_reason(world, &entity, prev.coarse_mm, prev.file_tolerance, prev.coarse_cause);
                crate::mesh_open::set(world, &entity, prev.hole.as_deref());
                view.set(StockDef { shape: prev.shape.clone() });
                crate::stock_proposal::land_entity(world, &entity, prev.proposed);
                if prev.copied {
                    view.add(crate::schema::CopiedStock);
                } else {
                    view.remove(world.component::<crate::schema::CopiedStock>());
                }
            }
            None => model::remove(world, &entity), // we created it
        }
        self.marks.write(world, false);
    }
}
