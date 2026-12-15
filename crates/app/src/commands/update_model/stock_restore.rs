//! The undo of an `UpdateModel`'s stock copies: the `FromModel` stocks of the
//! model get their old facets, chord, hole and revision back (moved out of
//! `update_model.rs` unchanged, #6594, to keep that file under 400 lines).
//! Provenance: our own command law (M3.1 B); no HSMWorks material consulted.

use flecs_ecs::prelude::*;

use super::UpdateModel;
use crate::model;
use crate::schema::Revision;

impl UpdateModel {
    /// Put the stock copies of the model back as they were before the update.
    pub(super) fn restore_stock_copies(&self, world: &World) {
        let Some(tris) = &self.prev_stock else {
            return;
        };
        for stock in super::stock_copies(world, &self.name) {
            model::set_facets(world, &stock, tris.clone());
            let (file_tolerance, coarse_cause) = model::name_of(world, &stock).and_then(|name| {
                self.prev_stock_causes.iter().find(|(saved, _, _)| saved == &name).map(|(_, tol, cause)| (*tol, *cause))
            }).unwrap_or((false, crate::schema::CoarseCause::General));
            crate::model_fidelity::set_with_reason(world, &stock, self.prev_stock_coarse_mm, file_tolerance, coarse_cause);
            crate::mesh_open::set(world, &stock, self.prev_stock_hole.as_deref());
            if let Some(saved) = model::name_of(world, &stock).and_then(|name| {
                self.prev_stock_revisions
                    .iter()
                    .find(|(saved, _)| saved == &name)
                    .map(|(_, revision)| *revision)
            }) {
                match saved {
                    Some(revision) => model::set_rev(world, &stock, revision.0),
                    None => {
                        stock.entity_view(world).remove(world.component::<Revision>());
                    }
                }
            }
        }
    }
}
