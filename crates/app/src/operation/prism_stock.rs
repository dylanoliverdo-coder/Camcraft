//! #9350: whether slices across the tool show all of the raw stock, for the stamp of the rapid law (`stamp_9001`).
//! An outline from slices misses the widest line of a stock that leans or lies. A prism along the tool has one section at
//! each height, so its verdict did not change and its paths keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor material.

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::geometry::{Point3, Triangle};

/// Two heights nearer than this (mm) are one.
const LEVEL: f64 = 1e-6;
/// The largest part of a normal along the tool that a side wall can have.
const UPRIGHT: f64 = 1e-9;

/// Is the stock that `setup` stands on a prism along the tool of `params`, and each box in the frame of the setup too (a
/// carried stock and a declared one can be read as their box)? `false` when one of them is not known.
pub(super) fn along_the_tool(world: &World, setup: Option<&str>, params: &OpParams) -> bool {
    let frame = match params.tilt() {
        Some(t) => match t.frame() {
            Some(f) => Some(f),
            None => return false,
        },
        None => None,
    };
    let along = |p: Point3| frame.as_ref().map_or(p.z, |f| f.z_local(p));
    let zero = along(Point3::ZERO);
    let axis = [Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 0.0, 1.0)].map(|p| along(p) - zero);
    let square = axis.iter().filter(|c| c.abs() > UPRIGHT).count() == 1;
    square && crate::setup_stock::effective_stock_facets(world, setup).is_some_and(|f| is_prism(&f, axis))
}

/// Each corner of `facets` is at the one end or at the other, and each facet
/// that joins the two is a side wall.
fn is_prism(facets: &[Triangle], axis: [f64; 3]) -> bool {
    let z = |p: Point3| p.x * axis[0] + p.y * axis[1] + p.z * axis[2];
    let (lo, hi) = facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(z).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    if !(lo.is_finite() && hi.is_finite()) {
        return false;
    }
    facets.iter().all(|t| {
        let at = [t.a, t.b, t.c].map(z);
        let (low, high) = (at.map(|z| (z - lo).abs() <= LEVEL), at.map(|z| (z - hi).abs() <= LEVEL));
        if low == [true; 3] || high == [true; 3] {
            return true;
        }
        let (u, v) = ([t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z], [t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let rise = n[0] * axis[0] + n[1] * axis[1] + n[2] * axis[2];
        (0..3).all(|k| low[k] || high[k]) && rise.abs() <= UPRIGHT * len
    })
}
