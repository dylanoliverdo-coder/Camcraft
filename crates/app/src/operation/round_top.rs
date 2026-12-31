//! #9400: the first traverse over a declared round. The mesh of a round stands
//! inside its circle, so with a side of the mesh on top the stock is higher than
//! its mesh: 0.24 mm on 100 mm, 0.72 mm on 300 mm. A clearance height between the
//! two tops posted, and the first rapid comes from an unknown X/Y. Generate and
//! the read at the post take the true round here (`verify::RoundBar`).
//!
//! Provenance: our own reading of the shop rule "never traverse through uncut
//! stock"; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::TiltedFrame;
use crate::geometry::{Aabb, Point3, Triangle, cube};
use crate::stock::StockShape;
use crate::verify::RoundBar;

use super::material::Material;
use super::stock_top_law::{kerf_stock, round_bar};
use super::SrcRef;

/// The round that the live read judges, in the world: the setup's stock where it
/// is declared as a cylinder and `stock` (or, for a Stock source, `material`) is
/// still its mesh. A box round a carried rest is no such mesh and gives `None`.
pub(super) fn declared(world: &World, setup: Option<&str>, stock: Option<&[Triangle]>, src: &SrcRef, material: &[Triangle]) -> Option<RoundBar> {
    let shape = crate::setup_stock::effective_stock_entity(world, setup).and_then(|e| crate::model::stock_def_of(world, &e));
    let round = matches!(shape, Some(StockShape::Cylinder { .. }));
    // A Stock source reads an uncut stock that is carried here as its mesh box.
    let carried = (round && stock.is_none() && matches!(src, SrcRef::Stock) && crate::setup_stock::uses_carried_stock(world, setup))
        .then(|| crate::setup_stock::effective_stock_facets(world, setup)).flatten();
    round_bar(round, carried.as_deref().or_else(|| kerf_stock(stock, src, material)))
}

/// `top` raised to the true top of `bar`; the two in one frame.
pub(super) fn over(top: f64, bar: Option<RoundBar>) -> f64 {
    bar.map_or(top, |b| top.max(b.top()))
}

/// [`over`] for a `bar` in the world, with `top` in the heights of `frame`.
pub(super) fn over_in(top: f64, bar: Option<RoundBar>, frame: Option<&TiltedFrame>) -> f64 {
    over(top, bar.map(|b| frame.map_or(b, |f| b.moved(|p| f.to_local(p)))))
}

/// `rides` (`first_traverse::rides_of`) with the true round of `bar`: a turn of
/// the work can bring each point of it to the top.
pub(super) fn ride(mut rides: Vec<Point3>, bar: Option<RoundBar>) -> Vec<Point3> {
    rides.extend(bar.into_iter().flat_map(|b| b.rims()));
    rides
}

/// A side of the round that is out of the box by less than this is float noise, mm.
const LEVEL: f64 = 1e-6;

/// #9412: the box of the round that `setup` takes from the setup before, for an
/// operation on the stock. `material_of` gives the box of its mesh, and with a side
/// of the mesh there the bar stands out of that box. `None` for each other source
/// or stock, and where the box of the mesh holds the round.
pub(super) fn carried_box(world: &World, setup: Option<&str>, src: &SrcRef) -> Option<(Point3, Point3)> {
    if !matches!(src, SrcRef::Stock) || !crate::setup_stock::uses_carried_stock(world, setup) {
        return None;
    }
    let mesh = crate::setup_stock::effective_stock_aabb(world, setup)?;
    let Aabb { min: lo, max: hi } = declared(world, setup, None, src, &[])?.bounds();
    let low = |m: f64, r: f64| if r < m - LEVEL { r } else { m };
    let high = |m: f64, r: f64| if r > m + LEVEL { r } else { m };
    let lo = Point3::new(low(mesh.min.x, lo.x), low(mesh.min.y, lo.y), low(mesh.min.z, lo.z));
    let hi = Point3::new(high(mesh.max.x, hi.x), high(mesh.max.y, hi.y), high(mesh.max.z, hi.z));
    (lo != mesh.min || hi != mesh.max).then_some((lo, hi))
}

/// The material and the stock box of a job, out to [`carried_box`]. A stock that
/// the setups before did cut is judged as its own box (`carried_stock::judged`,
/// #9336), and the caller does not ask here.
pub(super) fn hold_carried(world: &World, setup: Option<&str>, src: &SrcRef, material: &mut Material, stock_aabb: &mut Option<(Point3, Point3)>) {
    if let Some((lo, hi)) = carried_box(world, setup, src) {
        material.facets = cube(lo, hi).facets.to_vec();
        material.top = hi.z;
        *stock_aabb = Some((lo, hi));
    }
}

/// The box round the own block of `setup`, out to the true round where the block is
/// declared as one (#9404). The box is only made larger, so no top gets lower.
pub(super) fn block_box(world: &World, setup: &str) -> Option<Aabb> {
    let mesh = crate::model::stock_world_aabb_for(world, Some(setup))?;
    let e = crate::setup::stock_entity(world, Some(setup))?;
    let declared = matches!(crate::model::stock_def_of(world, &e), Some(StockShape::Cylinder { .. }));
    let Some(bar) = round_bar(declared, crate::model::world_facets(world, &e).as_deref()) else { return Some(mesh) };
    let round = bar.bounds();
    let (lo, hi) = (|a: Point3, b: Point3| Point3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)), |a: Point3, b: Point3| Point3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)));
    Some(Aabb { min: lo(mesh.min, round.min), max: hi(mesh.max, round.max) })
}
