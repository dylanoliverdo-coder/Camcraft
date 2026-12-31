//! Provenance: document stock placement and analytic grid construction from our own design (#2177, #2758).

use crate::geometry::Triangle;
use crate::stock_sim::{Dexel, auto_cell};

/// The stock a setup's program is cut from (#8681).
///
/// A setup that takes its stock from the one before it, when that carry is
/// refused, fails closed with the refusal: it does not fall through to the
/// old copy. An old copy reads the block it takes over, turned into this
/// setup. A box turned off the machine axes is the axis-square box that
/// holds that block. One [`crate::stock_follow::sim_frame`] call, shared by
/// every reader, names each other stock that is not square to the axes.
pub(crate) fn resolved_stock(
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
) -> Result<(flecs_ecs::prelude::Entity, crate::stock::StockShape, crate::schema::Location), String> {
    use crate::geometry::transform_point;
    use crate::model;
    use crate::stock::StockShape;
    let carried = crate::setup_stock::carried_origin_stock(world, setup);
    if crate::setup_stock::uses_carried_stock(world, setup) && carried.is_none() {
        return Err(carry_gap(world, setup));
    }
    let (stock_e, placed) = if let Some((origin, _, turn)) = carried.as_ref()
        && super::route::carried_copy_is_old(world, setup, origin, *turn)
        && let Some(e) = crate::setup::stock_entity(world, Some(origin))
    {
        let at = model::transform_of(world, &e).unwrap_or_default();
        let placed = crate::schema::Location {
            pos: transform_point(at.pos, turn.pos, turn.rot),
            rot: crate::geometry::quat_mul(turn.rot, at.rot),
        };
        (e, placed)
    } else {
        let stock_name = crate::setup::stock_entity_name(world, setup);
        let stock_e = model::find_by_name(world, &stock_name).ok_or_else(|| {
            format!("no stock '{stock_name}' - the program sim judges material, not air")
        })?;
        (stock_e, model::transform_of(world, &stock_e).unwrap_or_default())
    };
    let shape = model::stock_def_of(world, &stock_e).ok_or("the stock entity lost its shape")?;
    // Copy the bounds before the match. A guard that moves `carried` cannot
    // fail and still leave the value for the next arm.
    let box_aabb = carried.as_ref().map(|(_, aabb, _)| *aabb);
    let (shape, loc) = match crate::stock_follow::sim_frame(&shape, placed) {
        Ok(pair) => pair,
        Err(err)
            if err == crate::stock_follow::OBLIQUE_STOCK
                && matches!(shape, StockShape::Box { .. })
                && let Some(aabb) = box_aabb =>
        {
            // The turn rewrites nothing the analytic grid can cut. The box
            // that holds the turned block is what `carried_origin_stock`
            // already returns, and what the check read before this resolver.
            holding_box(aabb)
        }
        Err(err) => return Err(err),
    };
    Ok((stock_e, shape, loc))
}

/// Why a carried stock has no placed block: the named carry refusal, a
/// source with no stock, or a placement that is not finite.
fn carry_gap(world: &flecs_ecs::prelude::World, setup: Option<&str>) -> String {
    if let Some(why) = crate::setup_stock::carry_refusal_for(world, setup) {
        return why;
    }
    if !crate::setup_stock::carried_origin_has_stock(world, setup) {
        return "the setup before this one has no stock; set a stock on it, or give this setup its own stock".into();
    }
    "the setup takes its stock from the one before it, and that stock cannot be placed in this setup".into()
}

/// An axis-square box on the floor of `aabb`. The grid and the bounds
/// read a box from the centre of its floor.
fn holding_box(aabb: crate::geometry::Aabb) -> (crate::stock::StockShape, crate::schema::Location) {
    use crate::geometry::Point3;
    use crate::schema::Location;
    use crate::stock::StockShape;
    let dx = aabb.max.x - aabb.min.x;
    let dy = aabb.max.y - aabb.min.y;
    let dz = aabb.max.z - aabb.min.z;
    (
        StockShape::Box { dx, dy, dz },
        Location {
            pos: Point3::new((aabb.min.x + aabb.max.x) * 0.5, (aabb.min.y + aabb.max.y) * 0.5, aabb.min.z),
            rot: crate::geometry::IDENTITY_Q,
        },
    )
}

/// Facets of `stock_e` placed by `loc`, the frame [`resolved_stock`] returns.
pub(crate) fn placed_facets(
    world: &flecs_ecs::prelude::World,
    stock_e: &flecs_ecs::prelude::Entity,
    loc: &crate::schema::Location,
) -> Vec<Triangle> {
    use crate::geometry::transform_point;
    use crate::model;
    model::facets_of(world, stock_e)
        .unwrap_or_default()
        .iter()
        .map(|t| {
            Triangle::new(
                transform_point(t.a, loc.pos, loc.rot),
                transform_point(t.b, loc.pos, loc.rot),
                transform_point(t.c, loc.pos, loc.rot),
            )
        })
        .collect()
}

/// Why the stock is not clipped to the one of `setup`: that one is from a model, or it does not stand square to the
/// axes. `None` where it is, and where the setup has no stock.
pub(crate) fn clip_refusal(world: &flecs_ecs::prelude::World, setup: Option<&str>) -> Option<String> {
    let entity = crate::setup::stock_entity(world, setup)?;
    if matches!(crate::model::stock_def_of(world, &entity), Some(crate::stock::StockShape::FromModel { .. })) {
        return Some("the program sim cannot clip to a later setup's from-model stock - choose what the setup before it leaves behind as its stock so the machined stock is carried instead".into());
    }
    resolved_stock(world, setup).err()
}

/// The document's stock, as an axis-aligned grid in world. Box and
/// cylinder use analytic grids translated to the `Stock` entity's place.
/// A laid cylinder uses its round vertical sections (#2758); a stock
/// off the machine axes is refused. Model
/// stock builds from its facets placed in that same frame.
/// `simulate_document` and re-machining (M3.1 D) read the stock
/// through this law - one builder, two consumers, so a rest mask and
/// the deviation verdict always describe the same solid.
pub fn stock_grid(
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    tool_r: f64,
) -> Result<Dexel, String> {
    use crate::geometry::transform_point;
    use crate::stock::StockShape;

    // #8681: one resolution for the grid, the bounds and the carried body.
    let (stock_e, shape, loc) = resolved_stock(world, setup)?;
    let axis = transform_point(crate::geometry::Point3::new(0.0, 0.0, 1.0), crate::geometry::Point3::ZERO, loc.rot);
    let laid = matches!(shape, StockShape::Cylinder { .. }) && axis.z.abs() < 0.5;
    let along_x = axis.x.abs() > 0.5;
    let stock_facets: Vec<Triangle> = match &shape {
        StockShape::FromModel { .. } => placed_facets(world, &stock_e, &loc),
        _ => Vec::new(),
    };
    let (span_x, span_y) = match &shape {
        StockShape::Box { dx, dy, .. } => (*dx, *dy),
        StockShape::Cylinder { diameter, height } if laid => {
            if along_x { (*height, *diameter) } else { (*diameter, *height) }
        }
        StockShape::Cylinder { diameter, .. } => (*diameter, *diameter),
        StockShape::FromModel { .. } => {
            let (mut x0, mut x1, mut y0, mut y1) =
                (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for t in &stock_facets {
                for v in [t.a, t.b, t.c] {
                    x0 = x0.min(v.x);
                    x1 = x1.max(v.x);
                    y0 = y0.min(v.y);
                    y1 = y1.max(v.y);
                }
            }
            ((x1 - x0).max(0.0), (y1 - y0).max(0.0))
        }
    };
    // A program none of whose ops sweeps a tool through material (a
    // probe-only program, #592: the probe stays out of the plan) has no
    // radius to size the lattice by - `min` over nothing is +inf, and
    // an infinite cell was refused as "invalid stock simulation setup",
    // naming the wrong cause. The stock then simply stands uncut: size
    // its lattice by the span alone (the grid ceiling's floor), and the
    // verdict reads the raw stock against the part - clean when they
    // agree, rest where they don't, never a gouge it did not cut.
    // Exactly +inf (the empty fold), nothing wider: a NaN or negative
    // radius still reaches `auto_cell` and is refused by name (review
    // of #599) - only "no tool cut" falls back to the span.
    let sizing_r = if tool_r == f64::INFINITY { 0.0 } else { tool_r };
    let cell = auto_cell(sizing_r, span_x, span_y);
    let dex = match &shape {
        StockShape::Cylinder { diameter, height } if laid => {
            let mut d = Dexel::laid_cylinder(*diameter, *height, along_x, cell).map_err(|e| e.to_string())?;
            // The builder starts at the lower end of the horizontal axis.
            let mut pos = loc.pos;
            if along_x && axis.x < 0.0 { pos.x -= height; }
            if !along_x && axis.y < 0.0 { pos.y -= height; }
            d.translate_origin(pos.x, pos.y, pos.z);
            d
        }
        StockShape::FromModel { .. } => {
            Dexel::from_facets(&stock_facets, cell).map_err(|e| e.to_string())?
        }
        s => {
            let mut d = Dexel::from_shape(s, cell).map_err(|e| e.to_string())?;
            // The analytic grids are built origin-centered; the stock
            // entity's place moves the lattice itself, so the moves
            // stay in the world frame the viewport and post read.
            d.translate_origin(loc.pos.x, loc.pos.y, loc.pos.z);
            d
        }
    };
    Ok(dex)
}

/// #7236 (review of #7435): a box that holds ALL of `setup`'s uncut stock,
/// in the frame [`stock_grid`] builds in - read from the stock's own
/// shape, not from a grid sampled at cell centres, so a rib between two
/// centres stays inside it. A laid cylinder is bounded by its diameter
/// and length on every axis. `None` when the stock cannot be read or a
/// bound is not finite: the caller then has no bound.
pub fn stock_bounds(
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
) -> Option<(crate::geometry::Point3, crate::geometry::Point3)> {
    use crate::geometry::{Point3, transform_point};
    use crate::stock::StockShape;
    // The same block `stock_grid` builds (#8681): a refused carry and a bar
    // off the axes are none. A turned box is the box that holds it.
    let (stock_e, shape, loc) = resolved_stock(world, setup).ok()?;
    let p = loc.pos;
    let (lo, hi) = match &shape {
        StockShape::Box { dx, dy, dz } => (Point3::new(p.x - dx * 0.5, p.y - dy * 0.5, p.z), Point3::new(p.x + dx * 0.5, p.y + dy * 0.5, p.z + dz)),
        StockShape::Cylinder { diameter, height } => {
            let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, loc.rot);
            if axis.z.abs() < 0.5 {
                let s = diameter.max(*height);
                (Point3::new(p.x - s, p.y - s, p.z - s), Point3::new(p.x + s, p.y + s, p.z + s))
            } else {
                let r = diameter * 0.5;
                (Point3::new(p.x - r, p.y - r, p.z), Point3::new(p.x + r, p.y + r, p.z + height))
            }
        }
        StockShape::FromModel { .. } => {
            let mut b = (Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY), Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
            for t in placed_facets(world, &stock_e, &loc) {
                for v in [t.a, t.b, t.c] {
                    b = (Point3::new(b.0.x.min(v.x), b.0.y.min(v.y), b.0.z.min(v.z)), Point3::new(b.1.x.max(v.x), b.1.y.max(v.y), b.1.z.max(v.z)));
                }
            }
            b
        }
    };
    let finite = |q: Point3| q.x.is_finite() && q.y.is_finite() && q.z.is_finite();
    (finite(lo) && finite(hi) && lo.x <= hi.x && lo.y <= hi.y && lo.z <= hi.z).then_some((lo, hi))
}

/// World-frame XY footprint `(x0, x1, y0, y1)` of `setup`'s stock when it is
/// an axis-aligned analytic box (`None` for cylinders, meshes, oblique boxes,
/// or missing stock).
pub fn stock_box_xy(
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
) -> Option<(f64, f64, f64, f64)> {
    use crate::stock::StockShape;
    let (_, shape, loc) = resolved_stock(world, setup).ok()?;
    let StockShape::Box { dx, dy, .. } = shape else {
        return None;
    };
    if !(dx.is_finite() && dy.is_finite() && dx > 0.0 && dy > 0.0 && loc.pos.x.is_finite() && loc.pos.y.is_finite()) {
        return None;
    }
    Some((loc.pos.x - dx * 0.5, loc.pos.x + dx * 0.5, loc.pos.y - dy * 0.5, loc.pos.y + dy * 0.5))
}

#[cfg(test)]
#[path = "stock_grid_8681_tests.rs"]
mod tests;
