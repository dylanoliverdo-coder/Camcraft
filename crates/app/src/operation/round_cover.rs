//! #9258: the solid that holds the true round of a round stock, for the law of #9001 (`rapid_stack`). The mesh of the stock is a
//! polygon in the circle, so a holder beside the middle of a side can be in metal that the mesh does not have.
//! Provenance: our own stock-as-solid design; the regular polygon round a circle (`geometry::stock_cover::round_cover`).

use flecs_ecs::prelude::World;

use super::SrcRef;
use crate::geometry::{Triangle, transform_point};
use crate::{model, setup, setup_stock};

/// The round that `setup` stands on, uncut, in the frame of `setup_stock::effective_stock_facets`: the carried round where the
/// setup takes one, whatever block it declares itself. `None` for each other stock, and where the law reads a box in place of
/// the mesh: an operation on the Stock of a setup that takes its stock.
pub(super) fn of(world: &World, setup: Option<&str>, src: &SrcRef) -> Option<Vec<Triangle>> {
    let taken = setup_stock::uses_carried_stock(world, setup);
    if taken && matches!(src, SrcRef::Stock) {
        return None;
    }
    let (from, turn) = if taken {
        let (origin, _, turn) = setup_stock::carried_origin_stock(world, setup)?;
        (Some(origin), turn)
    } else {
        (setup.map(str::to_owned), crate::schema::Location::default())
    };
    let stock = setup::stock_entity(world, from.as_deref())?;
    let cover = crate::geometry::stock_cover::round_cover(&model::stock_def_of(world, &stock)?)?;
    let at = model::transform_of(world, &stock).unwrap_or_default();
    let place = |p| transform_point(transform_point(p, at.pos, at.rot), turn.pos, turn.rot);
    Some(cover.iter().map(|t| Triangle::new(place(t.a), place(t.b), place(t.c))).collect())
}
