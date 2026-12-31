//! #9183: the Arc descents of an Inside 2D Contour by a tool that does not
//! cut on center, under stock over Top Z. The arcs of two levels have
//! different radii, so the lower one can run under stock that the upper one
//! left. No feed cuts deeper than one stepdown.
//!
//! The measure reads the exact cover of each cell by the tool disc on each
//! short piece of the path. The part that is too deep is a thin sliver at the
//! rim of the disc: a map that samples points along the path can miss a cell
//! there on one pass and cut it on the next, and then reads a deep cut that
//! is not there, or none where there is one.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_bore,
//! contour_entry_arc).
//! Provenance: the rows of issue #9183, our own shape and plane geometry; no
//! vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Region;
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

use super::contour_blend_ramp::{params, ring};

/// The radius of the tool of `params`.
const R: f64 = 3.0;
const HALF: f64 = 21.0;
/// Cell of the height map, and the rim that the measure leaves out (mm). The
/// lane is on x = -1.5, so with these two a line of cells is on the edge of
/// the measured disc, where the sliver is.
const CELL: f64 = 0.1;
const RIM: f64 = 0.05;

/// The deepest feed and the deepest rapid in stock to `top`.
fn deepest(t: &Toolpath, top: f64) -> [f64; 2] {
    let (n, r) = ((2.0 * HALF / CELL) as usize, R - RIM);
    let mut height = vec![top; n * n];
    let mut worst = [0.0_f64; 2];
    let span = |a: f64, b: f64| {
        let (lo, hi) = (a.min(b) - r + HALF, a.max(b) + r + HALF);
        ((lo / CELL).floor().max(0.0) as usize)..((hi / CELL).ceil().max(0.0) as usize).min(n)
    };
    for m in &t.moves {
        let slot = usize::from(m.kind == MoveKind::Rapid);
        for (a, b) in m.segments3(0.0005) {
            if a.z.min(b.z) >= top {
                continue;
            }
            let pieces = ((b.z - a.z).abs() / 0.02).ceil().max(1.0) as usize;
            for s in 0..pieces {
                let at = |k: usize| {
                    let u = k as f64 / pieces as f64;
                    (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z))
                };
                let ((x0, y0, z0), (x1, y1, z1)) = (at(s), at(s + 1));
                for j in span(y0, y1) {
                    for i in span(x0, x1) {
                        let q = ((i as f64 + 0.5) * CELL - HALF - x0, (j as f64 + 0.5) * CELL - HALF - y0);
                        let Some((lo, hi)) = covered(q, (x1 - x0, y1 - y0), r) else { continue };
                        let z = (z0 + lo * (z1 - z0)).min(z0 + hi * (z1 - z0));
                        let h = &mut height[j * n + i];
                        if *h > z {
                            worst[slot] = worst[slot].max(*h - z);
                            *h = z;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The part of the piece `0 -> d` on which a disc of radius `r` covers `q`.
fn covered(q: (f64, f64), d: (f64, f64), r: f64) -> Option<(f64, f64)> {
    let (l2, q2) = (d.0 * d.0 + d.1 * d.1, q.0 * q.0 + q.1 * q.1);
    if l2 <= 0.0 {
        return (q2 <= r * r).then_some((0.0, 1.0));
    }
    let mid = (q.0 * d.0 + q.1 * d.1) / l2;
    let half2 = (r * r - q2) / l2 + mid * mid;
    if half2 < 0.0 {
        return None;
    }
    let (lo, hi) = ((mid - half2.sqrt()).max(0.0), (mid + half2.sqrt()).min(1.0));
    (lo <= hi).then_some((lo, hi))
}

/// The three rows of the issue, each with the stock as the application states
/// it and with `material_top` stated too, with the tool's radius for the arc
/// and with a smaller one.
#[test]
fn the_arc_descents_of_a_tool_that_does_not_cut_on_center_cut_one_stepdown() {
    let ell = [(-20.0, -20.0), (20.0, -20.0), (20.0, 2.0), (2.0, 2.0), (2.0, 20.0), (-20.0, 20.0)];
    let ell = Region::new(vec![ring(&ell)]).expect("L");
    for (stepdown, bottom_z, carried) in [(2.5, -7.5, 2.0), (4.0, -8.0, 4.0), (4.0, -8.0, 0.4)] {
        for material_top in [None, Some(carried)] {
            for arc_radius in [0.0, 3.0] {
                let base = params(Entry3D::Arc, false, Links { level: Link::Clearance, ..Links::PLANAR });
                let mut p = ContourParams {
                    side: Side::Inside,
                    lead: Lead::Arc { radius: 1.5 },
                    stepdown,
                    top_z: 0.0,
                    bottom_z,
                    clearance_z: 20.0,
                    retract_z: 10.0,
                    ..base
                };
                let a = &mut p.links.approach;
                (a.plunge_height, a.center_cutting, a.arc_radius) = (5.0, false, arc_radius);
                (a.stock_top, a.material_top) = (Some(carried), material_top);
                let t = contour(&ell, &p).expect("a legal contour");
                let case = format!("stepdown {stepdown}, stock +{carried}, material_top {material_top:?}, arc radius {arc_radius}");
                assert!(t.is_chained() && t.all_finite(), "{case}");
                let [feed, rapid] = deepest(&t, carried);
                assert!(feed > 0.9 * stepdown, "{case}: the measure must see the cut ({feed:.3})");
                assert!(feed <= stepdown + 0.005, "{case}: a feed cuts {feed:.3} mm deep; notes {:?}", t.notes);
                assert!(rapid <= 1e-6, "{case}: a rapid goes {rapid:.3} mm into stock");
            }
        }
    }
}
