//! The undo of an `UpdateModel`'s stock copies: the `FromModel` stocks of the
//! model get their old facets, chord, hole and revision back (moved out of
//! `update_model.rs` unchanged, #6594, to keep that file under 400 lines; the
//! list of the copies too, #8636).
//! #7475: each copy keeps its own snapshot. Two setups can hold copies of two
//! different models that had the same name (a delete and a new import between
//! them), so one shared snapshot gave one setup the other setup's stock.
//! Provenance: our own command law (M3.1 B); no HSMWorks material consulted.

use std::sync::Arc;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use super::UpdateModel;
use crate::geometry::Triangle;
use crate::model;
use crate::schema::{CoarseCause, Facets, Revision};
use crate::stock::StockShape;

/// Every stock entity that is a `FromModel` copy of `name` (M3.1 B's
/// gate: an update never writes into a box stock or into a copy of some
/// other model). M3.2 A widens this from "the stock" to "every setup's
/// stock" - two setups may re-place copies of the same model, and a
/// re-import must refresh both, the propagation law being about the
/// material, not about one setup's furniture.
pub(super) fn stock_copies(world: &World, name: &str) -> Vec<Entity> {
    model::named_entities(world)
        .into_iter()
        .filter(|(_, e)| model::is_stock(world, e))
        .filter(|(_, e)| {
            matches!(model::stock_def_of(world, e),
                Some(StockShape::FromModel { source }) if source == name)
        })
        .map(|(_, e)| e)
        .collect()
}

/// One stock copy as it stood when the update was made.
pub(super) struct StockCopy {
    name: String,
    tris: Option<Arc<[Triangle]>>,
    revision: Option<Revision>,
    coarse_mm: Option<f64>,
    file_tolerance: bool,
    cause: CoarseCause,
    hole: Option<String>,
}

impl StockCopy {
    pub(super) fn has_facets(&self) -> bool {
        self.tris.is_some()
    }
}

/// The snapshot of each copy, keyed by the stock's own name.
pub(super) fn snapshot(world: &World, copies: &[Entity]) -> Vec<StockCopy> {
    copies
        .iter()
        .filter_map(|stock| {
            model::name_of(world, stock).map(|name| StockCopy {
                name,
                tris: model::facets_of(world, stock),
                revision: stock.entity_view(world).try_get::<&Revision>(|revision| *revision),
                coarse_mm: crate::model_fidelity::chord_of(world, stock),
                file_tolerance: crate::model_fidelity::file_tolerance_of(world, stock),
                cause: crate::model_fidelity::cause_of(world, stock),
                hole: crate::mesh_open::hole_of(world, stock),
            })
        })
        .collect()
}

impl UpdateModel {
    /// Put each stock copy of the model back as it was before the update,
    /// from its own snapshot. A copy without a snapshot is left as it is.
    pub(super) fn restore_stock_copies(&self, world: &World) {
        for stock in stock_copies(world, &self.name) {
            let Some(saved) = model::name_of(world, &stock)
                .and_then(|name| self.prev_stocks.iter().find(|copy| copy.name == name))
            else {
                continue;
            };
            match &saved.tris {
                Some(tris) => model::set_facets(world, &stock, tris.clone()),
                None => {
                    stock.entity_view(world).remove(world.component::<Facets>());
                }
            }
            crate::model_fidelity::set_with_reason(world, &stock, saved.coarse_mm, saved.file_tolerance, saved.cause);
            crate::mesh_open::set(world, &stock, saved.hole.as_deref());
            match saved.revision {
                Some(revision) => model::set_rev(world, &stock, revision.0),
                None => {
                    stock.entity_view(world).remove(world.component::<Revision>());
                }
            }
        }
    }
}
