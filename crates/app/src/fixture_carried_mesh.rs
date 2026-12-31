//! Judging a fixture's closed mesh against the carried material (#1530):
//! the shape, not the box. A fixture the box flags is read by its real
//! faces - the steel on each material column's line (and on four lines
//! beside it), the rectangles between four neighbouring columns, and the
//! boundary tiles - so a vise is its jaws, not the box that spans the
//! part they grip. The mesh only acquits: whatever it cannot read keeps
//! the box's depth. Every line and every trim keeps
//! [`CARRIED_CONTACT_TOL`]: a fixture's known mesh error (#8432) never
//! widens the sideways allowance - the audit of #8432 showed a widened
//! allowance let a lip up to twice the tolerance wide slip between the
//! column lines - the post door reads the error only to choose the mesh
//! or the box (`fixture_carried::fixture_judge`).
//!
//! Provenance: our own design per #1530 and #8432 (the shape, not the
//! box; the recorded error chooses the judge, it never widens the
//! allowance); plain jaw-and-nest practice from machine-tool handbooks.
//! No vendor material consulted.

use crate::fixture::FixtureBox;
use crate::fixture_carried::{CARRIED_CONTACT_TOL, box_depth, cell_span, footprint, material, overlap, scan};
use crate::stock_sim::{Body, SCAN_WORK_BUDGET, ScanWork, boundary_mesh_penetration_within};
use camcraft_sim::fixture_mesh::{FixtureMesh, PrismReading};

/// The facets one fixture's mesh judgement may visit (#1530): past it
/// every column not yet read keeps its box depth. Bounds the gate on a
/// mesh every line meets many facets of (a fine fan, a dense nest): a
/// few seconds at most, and the answer stays on the safe side.
pub const MESH_VISIT_BUDGET: u64 = 50_000_000;

/// How deep the closed `mesh` (whose world box is `b`) stands in
/// `body`'s material (#1530): the worst of [`on_columns`] and
/// [`between_columns`], judged at the standard contact tolerance. `None`
/// when neither finds steel beyond [`CARRIED_CONTACT_TOL`]. `budget` is
/// the facet visits left ([`MESH_VISIT_BUDGET`] for one fixture), shared
/// by both; whatever it leaves unread keeps the box's depth.
#[must_use]
pub fn mesh_penetration(body: &Body, b: &FixtureBox, mesh: &FixtureMesh, budget: &mut u64) -> Option<f64> {
    let mut work = ScanWork::new(SCAN_WORK_BUDGET);
    let found = mesh_penetration_within(body, b, mesh, budget, &mut work);
    // A spent scan is no verdict: the box's depth stands (never "clear").
    if work.spent() { Some(found.unwrap_or(0.0).max((b.max.z - b.min.z).abs())) } else { found }
}

/// [`mesh_penetration`] paid from `work` (#7147): a spent `work` is no
/// verdict. Every line keeps [`CARRIED_CONTACT_TOL`]: a fixture's known
/// mesh error (#8432) never widens the sideways allowance.
pub(crate) fn mesh_penetration_within(body: &Body, b: &FixtureBox, mesh: &FixtureMesh, budget: &mut u64, work: &mut ScanWork) -> Option<f64> {
    let worst = on_columns(body, b, mesh, budget);
    let between = between_columns(body, b, mesh, budget, worst);
    let coarse = match (worst, between) {
        (Some(w), Some(d)) => Some(w.max(d)),
        (w, d) => w.or(d),
    };
    boundary_mesh_penetration_within(body, b, mesh, CARRIED_CONTACT_TOL, budget, coarse, work)
}

/// The steel ON the material columns the box holds: per column, the
/// least of its centre line and four lines [`CARRIED_CONTACT_TOL`] beside
/// it (a face at the centre is contact). A line no nudge reads, a spent
/// budget, and a footprint narrower than a cell keep the box's depth. A
/// column whose box depth cannot beat the worst depth already found is
/// not read: the verdict and its depth stand.
fn on_columns(body: &Body, b: &FixtureBox, mesh: &FixtureMesh, budget: &mut u64) -> Option<f64> {
    let t = CARRIED_CONTACT_TOL;
    scan(body, b, |k, c, inside, worst| {
        let boxed = box_depth(body, b, k);
        if !(boxed.is_finite() && boxed > t) || worst.is_some_and(|w| boxed <= w) {
            return None; // the box acquits, or cannot deepen the verdict
        }
        if !inside {
            return Some(boxed);
        }
        let stock = material(body, k);
        let mut depth = f64::INFINITY;
        for (dx, dy) in [(0.0, 0.0), (t, 0.0), (-t, 0.0), (0.0, t), (0.0, -t)] {
            let d = mesh.steel_on_line(c.x + dx, c.y + dy, budget)
                .map_or(boxed, |s| stock.iter().map(|&(lo, hi)| overlap(&s, lo, hi)).sum());
            depth = depth.min(d);
            if depth <= t {
                return None; // one line clear within the tolerance: contact
            }
        }
        Some(depth).filter(|d| d.is_finite())
    })
}

/// The steel BETWEEN the material columns (#1530 review): every
/// rectangle spanned by four neighbouring columns that all hold
/// material, trimmed by [`CARRIED_CONTACT_TOL`], is read whole against
/// the material the four share (the highest floor to the lowest top) -
/// conservative over the whole rectangle, so no feature narrower than
/// the pitch slips between the column lines. An unread rectangle keeps
/// the box's depth over that shared material. `worst` is the depth
/// already found; a rectangle that cannot beat it is not read.
fn between_columns(body: &Body, b: &FixtureBox, mesh: &FixtureMesh, budget: &mut u64, mut worst: Option<f64>) -> Option<f64> {
    let t = CARRIED_CONTACT_TOL;
    let dex = &body.dex;
    let (bx0, bx1, by0, by1) = footprint(b)?;
    let (bz0, bz1) = (b.min.z.min(b.max.z), b.max.z.max(b.min.z));
    let (ix0, ix1) = cell_span(bx0, bx1, dex.x0, dex.cell, dex.nx);
    let (iy0, iy1) = cell_span(by0, by1, dex.y0, dex.cell, dex.ny);
    for iy in iy0..iy1.min(dex.ny.saturating_sub(1)) {
        for ix in ix0..ix1.min(dex.nx.saturating_sub(1)) {
            let ks = [ix + iy * dex.nx, ix + 1 + iy * dex.nx, ix + (iy + 1) * dex.nx, ix + 1 + (iy + 1) * dex.nx];
            if ks.iter().any(|&k| body.empty_at(k)) {
                continue; // a boundary of the material: judged on its columns
            }
            let shared = ks.iter().skip(1).fold(material(body, ks[0]), |s, &k| shared_spans(&s, &material(body, k)));
            for (lo, hi) in shared {
                let reach = hi.min(bz1) - lo.max(bz0);
                if !(reach.is_finite() && reach > t) || worst.is_some_and(|w| reach <= w) {
                    continue; // the box acquits, or cannot deepen the verdict
                }
                let (c0, c1) = (dex.center(ix, iy), dex.center(ix + 1, iy + 1));
                let (x0, x1, y0, y1) = (c0.x + t, c1.x - t, c0.y + t, c1.y - t);
                // A rectangle too slim to read once trimmed (a pitch under
                // ~0.02 mm inverts it, x0 > x1) is not read: the box speaks.
                // Tested BEFORE the off-footprint test, which an inverted
                // rectangle always passes (#1530 review: it cleared a post
                // the box refuses). `!(..>=..)` also keeps the box on NaN.
                let slim = !(x1 - x0 >= 1e-3 && y1 - y0 >= 1e-3);
                if !slim && (x0.max(bx0) > x1.min(bx1) || y0.max(by0) > y1.min(by1)) {
                    continue; // the rectangle is off the footprint: no steel
                }
                let reading = if slim { PrismReading::Unread } else { mesh.steel_in_prism((x0, x1), (y0, y1), (lo, hi), t, budget) };
                let d = match reading {
                    PrismReading::Clear => continue,
                    PrismReading::Steel(d) => d.min(reach).max(f64::MIN_POSITIVE),
                    PrismReading::Unread => reach,
                };
                worst = Some(worst.map_or(d, |w| w.max(d)));
            }
        }
    }
    worst
}

fn shared_spans(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    a.iter().flat_map(|&(lo, hi)| b.iter().filter_map(move |&(l, h)| {
        let span = (lo.max(l), hi.min(h));
        (span.0 < span.1).then_some(span)
    })).collect()
}
