//! The line and arc walls of a die opening that is cut in a solid (#9435). A solid is meshed at
//! import, so each fillet of the opening is a run of short facets. The wire generator reads
//! those runs back as arcs (`wire_edm::model_arcs`, #3215); this module gives the same arcs,
//! on the ISO grid of the native job, to the writer of the DXF openings.
//!
//! A point moves by half a grid unit at most on each axis, 0.000005 mm. The writer then checks
//! the joints, the radii and the tangents exactly, as it does for a drawing.
//!
//! Provenance: our own glue over CamCraft's arc fit and native opening writer.

use camcraft_post::agie_setup::InspectionSegment;
use flecs_ecs::prelude::World;

use crate::geo2d::{Loop, Point2};
use crate::posting::agie::AgieJob;
use crate::schema::Operation;
use crate::wire_edm::{ArcSpan, model_arcs};

/// The ISO grid of the native geometry file: five decimal places.
const GRID: f64 = 100_000.0;

fn on_grid(p: Point2) -> Point2 {
    Point2::new((p.x * GRID).round() / GRID, (p.y * GRID).round() / GRID)
}

/// The walls of the opening `job.contour` with the arcs that the wire generator reads from the
/// same facets under the same chord. `None` when it reads no arc: the opening is a polygon.
pub(crate) fn agie_solid_walls(world: &World, op: &Operation, job: &AgieJob) -> Option<Vec<InspectionSegment>> {
    let excess = super::material::judged_excess(world, op.setup.as_deref(), &op.src);
    walls(&job.contour, crate::geometry::import::step::CHORD_CAP + excess)
}

fn walls(contour: &[[f64; 2]], chord: f64) -> Option<Vec<InspectionSegment>> {
    let ring = Loop::new(contour.iter().map(|p| Point2::new(p[0], p[1])).collect()).ok()?;
    let read = model_arcs(&[ring], &[], chord)?;
    let mut out = Vec::new();
    for span in read.chain.spans() {
        match *span {
            ArcSpan::Line { a, b } => out.push(InspectionSegment { start: on_grid(a), end: on_grid(b), arc: None }),
            ArcSpan::Arc { c, a, b, ccw, sweep, .. } => {
                let (c, a, b) = (on_grid(c), on_grid(a), on_grid(b));
                let turn = if ccw { sweep } else { -sweep };
                if a == b {
                    // A full circle is two half arcs, as for a drawing.
                    let far = Point2::new(2.0 * c.x - a.x, 2.0 * c.y - a.y);
                    let half = Some((c, 0.5 * turn));
                    out.push(InspectionSegment { start: a, end: far, arc: half });
                    out.push(InspectionSegment { start: far, end: a, arc: half });
                } else {
                    out.push(InspectionSegment { start: a, end: b, arc: Some((c, turn)) });
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 32 x 20 window with corners of radius `r`, each corner in `n` facets.
    fn window(r: f64, n: usize) -> Vec<[f64; 2]> {
        let corners = [(16.0 - r, 10.0 - r, 0.0f64), (r - 16.0, 10.0 - r, 90.0), (r - 16.0, r - 10.0, 180.0), (16.0 - r, r - 10.0, 270.0)];
        let at = |(x, y, from): (f64, f64, f64), i: usize| {
            let t = (from + 90.0 * i as f64 / n as f64).to_radians();
            [x + r * t.cos(), y + r * t.sin()]
        };
        corners.iter().flat_map(|c| (0..=n).map(move |i| at(*c, i))).collect()
    }

    #[test]
    fn the_corners_of_a_meshed_window_are_arcs_on_the_grid() {
        for r in [0.5, 1.0, 3.0, 9.0] {
            let found = walls(&window(r, 24), 0.01).expect("arcs");
            let arcs: Vec<_> = found.iter().filter_map(|w| w.arc.map(|(c, sweep)| (w, c, sweep))).collect();
            assert_eq!((found.len(), arcs.len()), (8, 4), "R{r}");
            for (w, c, sweep) in arcs {
                assert!((c.x.abs() - (16.0 - r)).abs() < 1e-9 && (c.y.abs() - (10.0 - r)).abs() < 1e-9, "R{r}: {c:?}");
                assert!((sweep.abs() - 90f64.to_radians()).abs() < 1e-6, "R{r}: {sweep}");
                for p in [w.start, w.end] {
                    assert!(((p.x - c.x).hypot(p.y - c.y) - r).abs() < 1e-9, "R{r}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_polygon_and_facets_past_the_chord_keep_their_straight_walls() {
        // Three facets for a corner of R9 stand 0.307 mm off the circle.
        assert!(walls(&window(9.0, 3), 0.01).is_none());
        assert!(walls(&[[0.0, 0.0], [30.0, 0.0], [30.0, 20.0], [0.0, 20.0]], 0.01).is_none());
    }
}
