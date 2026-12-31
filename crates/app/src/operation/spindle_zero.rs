//! The work zero that a lathe setup proposes (provisional, 23 Dec): on the
//! part's own axis, at its front face. The turning kinds refuse a part that
//! does not turn about the zero (`spindle_law`), so the first operation of a
//! setup at the model origin failed on most models.
//!
//! A proposal only. Nothing is placed, saved or posted until the user takes
//! it, and `spindle_law` judges the placed zero as it judges each other one.
//!
//! Provenance: our own design; the front face on the centreline is the usual
//! lathe zero of any turning handbook.

use flecs_ecs::prelude::World;

use super::spindle_law::{SPINDLE_TOL, spindle_reading};
use crate::geometry::Point3;
use crate::machine::Kind;
use crate::stock::StockShape;
use crate::{model, setup, setup_align};

/// The zero that the declared setup proposes, placed or not. `None` where its
/// machine is no lathe, or neither its one part nor its bar has an
/// axis along Z that the lathe can turn about.
#[must_use]
pub fn spindle_zero(world: &World, declared: Option<&str>) -> Option<Point3> {
    if crate::part_in_spindle::work_kind(world, declared) != Kind::Lathe {
        return None;
    }
    let mut parts = model::model_entities(world).into_iter().filter(|(_, e)| setup_align::is_part(world, e));
    let (_, part) = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let facets = setup_align::facets_in(world, &part, declared)?;
    let points = || facets.iter().flat_map(|t| [t.a, t.b, t.c]).filter(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
    let front = points().map(|p| p.z).reduce(f64::max)?;
    // The fitted axis where it meets the front face; then the middle of the
    // part, for a mesh whose fit is a hair off its own middle.
    let fitted = crate::multiaxis::axis::fit_report(&facets).ok().map(|f| f.axis).filter(|a| a.dir.z.abs() > 1e-9).map(|a| {
        let along = (front - a.origin.z) / a.dir.z;
        [a.origin.x + a.dir.x * along, a.origin.y + a.dir.y * along]
    });
    let span = |of: fn(&Point3) -> f64| {
        let (lo, hi) = points().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(of(&p)), hi.max(of(&p))));
        0.5 * (lo + hi)
    };
    // To 0.0001 mm: the last digits are noise, and the law judges the
    // rounded point.
    let round = |v: f64| (v * 1e4).round() / 1e4 + 0.0;
    let middle = [span(|p| p.x), span(|p| p.y)];
    let at = |[x, y]: [f64; 2]| Point3::new(round(x), round(y), round(front));
    let turns = |z: &Point3| spindle_reading(&facets, [z.x, z.y, z.z]).map(|r| r.worst() <= SPINDLE_TOL);
    if let Some(z) = fitted.into_iter().chain([middle]).map(at).find(|z| turns(z) == Some(true)) {
        return Some(z);
    }
    // A part that reads as no revolve (a spline, a square) is turned from its
    // bar: the bar's axis, when the part stands in the middle of it.
    let z = at(middle);
    let bar = model::stock_def_of(world, &setup::stock_entity(world, declared)?)?;
    let b = model::stock_world_aabb_for(world, declared)?;
    let centred = (0.5 * (b.min.x + b.max.x) - z.x).abs() < 1e-3 && (0.5 * (b.min.y + b.max.y) - z.y).abs() < 1e-3;
    (turns(&z).is_none() && matches!(bar, StockShape::Cylinder { .. }) && centred).then_some(z)
}
