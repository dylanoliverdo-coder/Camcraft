//! Provenance: exact document inputs for the prefix computation cache, from the #6555 design.

use std::hash::{DefaultHasher, Hasher};

use flecs_ecs::prelude::World;

use super::super::ahead::Ahead;
use crate::cl::{Move, MoveKind};
use crate::geometry::{Point3, transform_point};
use crate::stock::StockShape;

fn point(h: &mut impl Hasher, p: Point3) {
    for v in [p.x, p.y, p.z] {
        h.write_u64(v.to_bits());
    }
}

pub(super) fn stock(world: &World, setup: Option<&str>, min_r: f64) -> Option<(u64, f64)> {
    let mut h = DefaultHasher::new();
    h.write(b"camcraft-stock-chain-v1");
    crate::operation::write_setup_stock(world, setup, &mut h)?;
    h.write(b"column");
    h.write(crate::machine::kind_of_setup(world, setup).word().as_bytes());
    let e = crate::model::find_by_name(world, &crate::setup::stock_entity_name(world, setup))?;
    let shape = crate::model::stock_def_of(world, &e)?;
    let (shape, loc) = crate::stock_follow::sim_frame(&shape, crate::model::transform_of(world, &e).unwrap_or_default()).ok()?;
    // Use the unplaced analytic dimensions, just as stock_grid does.
    // Subtracting placed endpoints can lose bits at large offsets.
    let (x, y) = match shape {
        StockShape::Box { dx, dy, .. } => (dx, dy),
        StockShape::Cylinder { diameter, height } => {
            let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, loc.rot);
            if axis.z.abs() >= 0.5 {
                (diameter, diameter)
            } else if axis.x.abs() > 0.5 {
                (height, diameter)
            } else {
                (diameter, height)
            }
        }
        StockShape::FromModel { .. } => {
            let facets = crate::model::facets_of(world, &e)?;
            // The stamp's geometry signature can survive a retessellation.
            // The raster reads the vertices and their order.
            h.write_usize(facets.len());
            let (mut x0, mut x1, mut y0, mut y1) =
                (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for t in facets.iter() {
                for p in [t.a, t.b, t.c] {
                    point(&mut h, p);
                    let p = transform_point(p, loc.pos, loc.rot);
                    x0 = x0.min(p.x);
                    x1 = x1.max(p.x);
                    y0 = y0.min(p.y);
                    y1 = y1.max(p.y);
                }
            }
            ((x1 - x0).max(0.0), (y1 - y0).max(0.0))
        }
    };
    let r = if min_r == f64::INFINITY { 0.0 } else { min_r };
    let cell = crate::stock_sim::auto_cell(r, x, y);
    h.write_u64(cell.to_bits());
    Some((h.finish(), cell))
}

fn number(h: &mut impl Hasher, value: Option<f64>) {
    h.write_u8(u8::from(value.is_some()));
    if let Some(value) = value {
        h.write_u64(value.to_bits());
    }
}

pub(super) fn next(parent: u64, op: &Ahead, sig: u64, moves: &[Move]) -> u64 {
    let mut h = DefaultHasher::new();
    h.write_u64(parent);
    h.write_u64(sig);
    h.write_u8(op.kind.info().tag);
    h.write_u64(op.radius.to_bits());
    h.write_u8(u8::from(op.ball));
    h.write_u8(u8::from(op.drill));
    h.write_u8(u8::from(op.flat_drill));
    number(&mut h, op.cone.map(|cone| cone.cot));
    number(&mut h, op.cone.map(|cone| cone.tip_radius));
    number(&mut h, op.corner);
    h.write_u64(op.band.to_bits());
    // The existing stamp signature rounds positions and omits pose.
    // Borrow exact moves for the computation key without cloning them.
    h.write_usize(moves.len());
    for m in moves {
        h.write_u8(match m.kind {
            MoveKind::Rapid => 0,
            MoveKind::Feed => 1,
            MoveKind::Plunge => 2,
        });
        point(&mut h, m.from);
        point(&mut h, m.to);
        number(&mut h, m.feed);
        match m.arc {
            Some(arc) => {
                h.write_u8(1);
                h.write_u64(arc.center.x.to_bits());
                h.write_u64(arc.center.y.to_bits());
                h.write_u8(arc.plane.g_code());
                h.write_u8(u8::from(arc.ccw));
            }
            None => h.write_u8(0),
        }
        h.write_u8(u8::from(m.axis.is_some()));
        if let Some(axis) = m.axis {
            for v in axis {
                h.write_u64(v.to_bits());
            }
        }
        number(&mut h, m.rotary);
    }
    h.finish()
}
