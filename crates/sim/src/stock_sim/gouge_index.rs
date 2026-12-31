//! The envelope gouge scan's walk (#7090): `facet_gouge`'s lattice bins,
//! each facet and each bin bounded by a 3-D box, so a facet that cannot
//! stand nearer than `r - best` to a ball centre is never paid an exact
//! distance. Split from `gouge.rs`, which keeps the distance kernels.
//!
//! Provenance: axis-aligned box distance bounds and branch-and-bound
//! nearest search (Ericson, "Real-Time Collision Detection" 4.2, 5.1);
//! our own design notes. Nothing from vendor material.
//!
//! ## The law here
//!
//! - **Same walk, same order, fewer exact distances.** The bins, the band
//!   walk and the facet order are the unpruned scan's. A bin or a facet is
//!   skipped only when its box stands farther than `r - best + eps` from
//!   the segment's box. Then every exact distance it holds is at least
//!   `r - best` as computed, so its deviation is not above `best`, and the
//!   strict `dev > best` update could not have fired. Each update the
//!   unpruned scan makes happens at the same place with the same value:
//!   the answer (`gouge`, `at`) is the same, bit for bit.
//! - **`eps` covers the kernel, not the geometry.** The face test of
//!   `dist_seg_tri` accepts a foot `1e-9` (barycentric) outside its facet,
//!   and floats round; so a computed distance can stand a little under the
//!   true one. `eps` is `2e-8` of the scan's largest coordinate (plus
//!   `1e-12`) - many times both. A sliver facet (normal under `1e-6` of its box squared), whose
//!   barycentric test rounds without bound, gets an unbounded box and is
//!   always measured.
//! - **Work is counted, not estimated.** The budget counts the box tests
//!   and the exact distances the walk actually made; over either, the scan
//!   refuses by name (the caller says "not judged").

use super::gouge::dist_seg_tri;
use super::kernel::StockError;
use super::scan_arc::ScanArc;
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

/// The work one gouge scan may do before it refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GougeBudget {
    /// Exact segment/facet distances: the expensive half.
    pub exact: usize,
    /// Box tests, of a bin or of a facet: the cheap half.
    pub tests: usize,
}

impl GougeBudget {
    /// The budget every shipped verdict scans under.
    pub(super) const SHIPPED: GougeBudget = GougeBudget { exact: 60_000_000, tests: 1_000_000_000 };
}

/// The work one gouge scan did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GougeWork {
    pub exact: usize,
    pub tests: usize,
}

/// The lattice the scan bins on (`envelope_scan_lift`'s).
#[derive(Clone, Copy, Debug)]
pub(super) struct GougeLattice {
    pub x0: f64,
    pub y0: f64,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
}

#[derive(Clone, Copy, Debug)]
struct Aabb {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Aabb {
    const EMPTY: Aabb = Aabb { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3] };
    const ALL: Aabb = Aabb { lo: [f64::NEG_INFINITY; 3], hi: [f64::INFINITY; 3] };

    fn of(ps: &[Point3]) -> Aabb {
        let mut b = Aabb::EMPTY;
        for p in ps {
            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                b.lo[k] = b.lo[k].min(v);
                b.hi[k] = b.hi[k].max(v);
            }
        }
        b
    }

    fn join(&mut self, o: &Aabb) {
        for k in 0..3 {
            self.lo[k] = self.lo[k].min(o.lo[k]);
            self.hi[k] = self.hi[k].max(o.hi[k]);
        }
    }

    fn grown(mut self, d: f64) -> Aabb {
        for k in 0..3 {
            self.lo[k] -= d;
            self.hi[k] += d;
        }
        self
    }

    /// The squared gap between two boxes: no point of one stands nearer
    /// than its root to any point of the other.
    fn gap2(&self, o: &Aabb) -> f64 {
        let mut s = 0.0;
        for k in 0..3 {
            let g = (o.lo[k] - self.hi[k]).max(self.lo[k] - o.hi[k]).max(0.0);
            s += g * g;
        }
        s
    }
}

/// A facet's box, unbounded for a sliver whose face test cannot be bounded.
fn facet_box(t: &Triangle) -> Aabb {
    let b = Aabb::of(&[t.a, t.b, t.c]);
    let ext = (0..3).map(|k| b.hi[k] - b.lo[k]).fold(0.0, f64::max);
    let (e0, e1) = ((t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z), (t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z));
    let n = (e0.1 * e1.2 - e0.2 * e1.1, e0.2 * e1.0 - e0.0 * e1.2, e0.0 * e1.1 - e0.1 * e1.0);
    let nn = n.0 * n.0 + n.1 * n.1 + n.2 * n.2;
    if nn > 1e-24 && nn < 1e-12 * ext.powi(4) { Aabb::ALL } else { b }
}

/// The deepest stand of the model inside the balls swept along `segs`, and
/// the XY of the facet it stands at, with the work the walk did. `prune`
/// false walks every bin facet, the scan as it was before #7090: the
/// equality tests compare the two.
#[allow(clippy::too_many_arguments)] // the scan's whole geometry frame, threaded once from envelope_scan
pub(super) fn facet_gouge_within(
    facets: &[Triangle],
    segs: &[(Point3, Point3)],
    arcs: &[Option<ScanArc>],
    r: f64,
    lat: GougeLattice,
    budget: GougeBudget,
    prune: bool,
) -> Result<(f64, Point2, GougeWork), StockError> {
    let GougeLattice { x0, y0, cell, nx, ny } = lat;
    let mut work = GougeWork::default();
    if segs.is_empty() || facets.is_empty() {
        return Ok((0.0, Point2::new(0.0, 0.0), work));
    }
    let fx = |v: f64, o: f64, n: usize| ((v - o) / cell).floor().clamp(0.0, n as f64 - 1.0) as usize;
    // Facet bins: every triangle in every cell its XY bounding box
    // touches - the `part_surface` rasterization shape, now answering
    // "which surfaces live near this stretch of path". Each bin keeps the
    // union of its facets' boxes.
    let mut bins: Vec<Vec<u32>> = vec![Vec::new(); nx * ny];
    let mut bin_box = vec![Aabb::EMPTY; nx * ny];
    let mut boxes = Vec::with_capacity(facets.len());
    let mut span = 0.0f64;
    for (fi, t) in facets.iter().enumerate() {
        let (a, b, c) = (t.a, t.b, t.c);
        let fb = facet_box(t);
        boxes.push(fb);
        if !(a.is_finite() && b.is_finite() && c.is_finite()) {
            continue; // the scan validates the model before arriving
        }
        for p in [a, b, c] {
            span = span.max(p.x.abs()).max(p.y.abs()).max(p.z.abs());
        }
        let (i0, i1) = (fx(a.x.min(b.x).min(c.x), x0, nx), fx(a.x.max(b.x).max(c.x), x0, nx));
        let (j0, j1) = (fx(a.y.min(b.y).min(c.y), y0, ny), fx(a.y.max(b.y).max(c.y), y0, ny));
        for iy in j0..=j1 {
            for ix in i0..=i1 {
                bins[ix + iy * nx].push(fi as u32);
                bin_box[ix + iy * nx].join(&fb);
            }
        }
    }
    let bulges: Vec<f64> = (0..segs.len()).map(|si| arcs.get(si).copied().flatten().map_or(0.0, |a| a.bulge())).collect();
    for (si, ((sa, sb), bulge)) in segs.iter().zip(&bulges).enumerate() {
        // The arc piece's own ends count too: they may stand off the chord's.
        let ends = arcs.get(si).copied().flatten().map_or([*sa, *sb], |a| a.ends());
        for p in [sa, sb, &ends[0], &ends[1]] {
            span = span.max(p.x.abs() + bulge).max(p.y.abs() + bulge).max(p.z.abs() + bulge);
        }
    }
    let eps = 2e-8 * span + 1e-12;
    let mut seen = vec![u32::MAX; facets.len()];
    let mut best = 0.0f64;
    let mut at = Point2::new(0.0, 0.0);
    for (si, (sa, sb)) in segs.iter().enumerate() {
        let epoch = si as u32;
        // An XY arc piece (#413, `scan_arc`) reaches past its chord by
        // its bulge: the walk grows by it, the distance is the arc's, and
        // the segment's box grows by it too.
        let arc = arcs.get(si).copied().flatten();
        let bulge = bulges[si];
        let r_walk = r + bulge;
        // The piece stands on its own circle: a radius ramp (end radii
        // differ) or the 1e-6 centre snap puts its ends off the chord's,
        // so the box holds the piece's ends too, then grows by the bulge.
        let seg_box = match arc {
            Some(a) => {
                let [pa, pb] = a.ends();
                Aabb::of(&[*sa, *sb, pa, pb]).grown(bulge)
            }
            None => Aabb::of(&[*sa, *sb]).grown(bulge),
        };
        // (u, v): the band walk's axes, u the one the segment runs
        // mostly along - so slices are few and per-slice bands thin
        // (slope at most 1, so a slice's band costs O(r/cell)).
        let xmajor = (sb.x - sa.x).abs() >= (sb.y - sa.y).abs();
        let (ua, va, ub, vb) = if xmajor { (sa.x, sa.y, sb.x, sb.y) } else { (sa.y, sa.x, sb.y, sb.x) };
        let (u0, o_u, v0, o_v) = if xmajor { (x0, nx, y0, ny) } else { (y0, ny, x0, nx) };
        let (du, dv) = (ub - ua, vb - va);
        let (umin, umax) = (ua.min(ub), ua.max(ub));
        // Columns whose grown window can reach the segment at all:
        // left of these, every facet point sits farther than r from
        // every segment point and can only contribute dev <= 0.
        let (k0, k1) = (fx(umin - r_walk, u0, o_u), fx(umax + r_walk, u0, o_u));
        for k in k0..=k1 {
            let (w0, w1) = ((u0 + k as f64 * cell - r_walk).max(umin), (u0 + (k + 1) as f64 * cell + r_walk).min(umax));
            if w0 > w1 {
                continue; // outside the path's reach in u
            }
            let (ta, tb) = if du.abs() > f64::EPSILON {
                (((w0 - ua) / du).clamp(0.0, 1.0), ((w1 - ua) / du).clamp(0.0, 1.0))
            } else {
                (0.0, 1.0) // a plunge: the whole segment is one u
            };
            let (vy0, vy1) = (va + dv * ta, va + dv * tb);
            let (l0, l1) = (fx(vy0.min(vy1) - r_walk, v0, o_v), fx(vy0.max(vy1) + r_walk, v0, o_v));
            for l in l0..=l1 {
                let (ix, iy) = if xmajor { (k, l) } else { (l, k) };
                let bin = ix + iy * nx;
                // Nothing in reach can deepen `best` past this bound.
                let reach = (r - best) + eps;
                if prune {
                    if bins[bin].is_empty() {
                        continue; // no facet to test: no box test paid
                    }
                    work.tests += 1;
                    if work.tests > budget.tests {
                        return Err(over("box tests", budget.tests));
                    }
                    if seg_box.gap2(&bin_box[bin]) > reach * reach {
                        continue; // the facets stay unseen: a later bin may still test them
                    }
                }
                for fi in bins[bin].iter().copied() {
                    if seen[fi as usize] == epoch {
                        continue; // this facet already answered for this segment
                    }
                    seen[fi as usize] = epoch;
                    if prune {
                        work.tests += 1;
                        if work.tests > budget.tests {
                            return Err(over("box tests", budget.tests));
                        }
                        if seg_box.gap2(&boxes[fi as usize]) > ((r - best) + eps).powi(2) {
                            continue;
                        }
                    }
                    work.exact += 1;
                    if work.exact > budget.exact {
                        return Err(over("exact facet/path distances", budget.exact));
                    }
                    let t = &facets[fi as usize];
                    let dc = dist_seg_tri(*sa, *sb, t);
                    let d = match arc {
                        // A chord a bulge past the ball: the arc is too.
                        Some(a) if dc - bulge < r => a.dist_tri(t),
                        _ => dc,
                    };
                    let dev = r - d;
                    if dev > best {
                        best = dev;
                        at = Point2::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0);
                    }
                }
            }
        }
    }
    Ok((best.max(0.0), at, work))
}

fn over(what: &str, cap: usize) -> StockError {
    StockError::Invalid(format!(
        "envelope gouge scan needs more than {cap} {what}; the model is too large for a verdict on this lattice"
    ))
}

#[cfg(test)]
#[path = "gouge_index_tests.rs"]
mod tests;
