//! The way from one hole of a V2 Bore (#4889) to the next one at the clearance
//! plane, against the fixtures that are higher than it.
//! Provenance: our own design record `docs/decisions/4889-v2-bore.md`; the
//! distance of a segment from a rectangle is elementary plane geometry.

use super::{BoreV2Job, at_hole};
use crate::geo2d::{Point2, point_segment_distance};
use crate::geometry::Point3;
use crate::machining2d::face::GenError;
use crate::machining2d::{Band, BoreHole, BoreParams};

/// The distance from the box `[x0, y0, x1, y1]` to the segment from `a` to `b`: 0 where they meet.
pub(super) fn box_gap([x0, y0, x1, y1]: [f64; 4], a: Point2, b: Point2) -> f64 {
    let to_box = |q: Point2| (x0 - q.x).max(q.x - x1).max(0.0).hypot((y0 - q.y).max(q.y - y1).max(0.0));
    // The part of the segment between the two sides of each axis.
    let clip = |(lo, hi): (f64, f64), from: f64, step: f64, min: f64, max: f64| {
        if step.abs() < 1e-12 {
            return if from < min || from > max { (1.0, 0.0) } else { (lo, hi) };
        }
        let (s, t) = ((min - from) / step, (max - from) / step);
        (lo.max(s.min(t)), hi.min(s.max(t)))
    };
    let span = clip(clip((0.0, 1.0), a.x, b.x - a.x, x0, x1), a.y, b.y - a.y, y0, y1);
    if span.0 <= span.1 {
        return 0.0;
    }
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| point_segment_distance(Point2::new(x, y), a, b));
    corners.into_iter().fold(to_box(a).min(to_box(b)), f64::min)
}

/// The way from one hole to the next at the clearance plane is free of each fixture that is higher than it.
pub(super) fn traverse(p: &BoreParams, job: &BoreV2Job<'_>, flute: &Band, from: Point3, to: Point3, h: &BoreHole) -> Result<(), GenError> {
    let (a, b) = (Point2::new(from.x, from.y), Point2::new(to.x, to.y));
    for o in job.obstacles {
        let [x0, y0, _, x1, y1, top] = o.bx;
        let gap = box_gap([x0, y0, x1, y1], a, b);
        if let Some(band) = std::iter::once(flute).chain(job.bands).find(|t| p.clearance_z + t.lo <= top + 1e-6 && gap <= t.r + 1e-6) {
            let what = format!("on the way to it at the clearance plane the {} (Ø{:.1}) would meet the {}, which stands up to Z{top:.3}: raise the clearance plane", band.name, 2.0 * band.r, o.who);
            return Err(at_hole(h, &what));
        }
    }
    Ok(())
}
