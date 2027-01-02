//! What the read of the spindle nose ([`super::nose_in_stock`], #10179) starts from: the uncut stock of an operation, as a field that
//! convicts and as one that acquits, and what the tool takes away. Our own code; no vendor material consulted.

use flecs_ecs::prelude::World;

use super::Operation;
use super::tilted_retract::finished_part;
use crate::cl::Toolpath;
use crate::geometry::{Aabb, Point3, Triangle};
use crate::model;
use crate::stock_sim::{Dexel, auto_cell};
use crate::verify::OwnCut;

pub(super) const NO_CARRY: &str = "the stock from the setup before cannot be read";

/// Is this the mesh of a box along the axes?
pub(super) fn is_box(facets: &[Triangle]) -> bool {
    let Some(b) = crate::setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c])) else { return false };
    let on = |v: f64, lo: f64, hi: f64| v == lo || v == hi;
    let corner = |p: &Point3| on(p.x, b.min.x, b.max.x) && on(p.y, b.min.y, b.max.y) && on(p.z, b.min.z, b.max.z);
    let six = |t: &Triangle| {
        let (a, b, c) = (t.a, t.b, t.c);
        a.x * (b.y * c.z - b.z * c.y) + a.y * (b.z * c.x - b.x * c.z) + a.z * (b.x * c.y - b.y * c.x)
    };
    let (whole, volume) = ((b.max.x - b.min.x) * (b.max.y - b.min.y) * (b.max.z - b.min.z), facets.iter().map(six).sum::<f64>().abs() / 6.0);
    facets.len() == 12 && facets.iter().all(|t| [t.a, t.b, t.c].iter().all(corner)) && (volume - whole).abs() <= 1e-6 * whole
}

/// The solid of `facets` as columns that a tool of radius `r` is read on: the height at the centre of each cell.
pub(super) fn mesh_grid(facets: &[Triangle], r: f64) -> Result<Dexel, String> {
    Dexel::from_facets(facets, cell_for(facets, r)?).map_err(|e| e.to_string())
}

/// The same, and no part of the solid is over it.
pub(super) fn covering(facets: &[Triangle], r: f64) -> Result<Dexel, String> {
    Dexel::covering(facets, cell_for(facets, r)?).map_err(|e| e.to_string())
}

fn cell_for(facets: &[Triangle], r: f64) -> Result<f64, String> {
    let b: Aabb = crate::setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c])).ok_or("the stock has no shape")?;
    Ok(auto_cell(r, b.max.x - b.min.x, b.max.y - b.min.y))
}

/// The uncut stock that the operation starts on; the part where the setup has no stock. `Err`: the setup takes the stock of the one
/// before it, and that stock cannot be read.
pub(super) fn own_stock(world: &World, op_name: &str, op: &Operation, radius: f64) -> Result<Option<Vec<Triangle>>, String> {
    let setup = op.setup.as_deref();
    let judged = super::carried_stock::judged(world, op_name, setup, radius);
    let lost = judged.is_err();
    let carried = judged.ok().and_then(|j| j.stock).map(|s| s.0);
    let own = carried.or_else(|| crate::setup_stock::effective_stock_facets(world, setup));
    if own.is_none() && lost {
        return Err(NO_CARRY.into());
    }
    let own = own.map(|mesh| super::round_top::declared(world, setup, Some(&mesh), &op.src, &[]).map_or(mesh, |bar| bar.solid()));
    Ok(own.or_else(|| finished_part(world, op).ok()).filter(|f| !f.is_empty()))
}

/// What the tool surely takes away: the flat face of a drill stands over its point, and the face of a piloted counterbore over its
/// pilot. `None`: a tool that opens no column from the top.
pub(super) fn own_cut(world: &World, op_name: &str, path: &Toolpath) -> Result<Option<OwnCut>, String> {
    let entity = model::find_by_name(world, op_name).ok_or("the operation is gone")?;
    let planned = crate::stock_sim::plan_ops(world, &[(op_name.to_owned(), entity)])?;
    let Some((face, first)) = planned.first().and_then(|p| p.moves.first().map(|m| (p, m))) else { return Ok(None) };
    let over = path.moves.first().map_or(0.0, |m| first.to.z - m.to.z).max(0.0);
    let cut = OwnCut { radius: face.radius, ball: face.ball, cone: face.cone, corner: face.corner, lift: over };
    Ok(Some(match face.cone {
        Some(cot) if face.drill => OwnCut { cone: None, corner: None, ball: false, lift: over + face.radius * cot, ..cut },
        _ => cut,
    }))
}

/// The places that show a block which is not proved to be the first one.
///
/// # Errors
/// The program ahead is refused.
pub(super) fn beside(world: &World, op_name: &str, op: &Operation, radius: f64) -> Result<Vec<[f64; 3]>, String> {
    let setup = op.setup.as_deref();
    if crate::rest::blocks_past_the_first(world, op_name, setup)?.is_empty() {
        return Ok(Vec::new());
    }
    let carried = super::carried_stock::judged(world, op_name, setup, radius).ok().and_then(|j| j.stock);
    super::blocks_beside::apart(world, op_name, setup, carried.as_ref())
}
