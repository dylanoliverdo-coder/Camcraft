//! #9139, #9199: the columns where a declared block has material that the uncut carried stock does not have - our own design notes (a height field read at sample points, a concave top is at or over the hull of its samples), no vendor material consulted.
//!
//! A round, a stepped model and a turned box do not fill their bounding box.
//! Where a later setup declares a block over the empty part, the carried grid
//! holds nothing there, or a lower top, and a law reads that as cut away.
//!
//! - **The two stocks are read at the same points.** Each column is read at
//!   its centre, moved into the bounds of the declared block. Two equal
//!   shapes thus have no gap, and a column on the rim of the block is read
//!   on that rim.
//! - **A gap is one column wider than it reads.** A column with a gap in a
//!   neighbour starts at the declared top too. For a box over a convex stock
//!   (a box, a bar, at each turn) this is a proof: the top of a convex stock
//!   is concave, so nine samples at or over a plane hold the column between
//!   them. The column beside a side of the block is raised too: a holder that
//!   is less than half a column in the side covers no centre inside of it. In a
//!   mesh that is not convex, a slot narrower than a column can
//!   be missed, as in each grid of this module.
//! - **Under the carried stock is a gap too** (#9199). A column holds one top
//!   and no bottom, so a column that an earlier setup cut through reads as air
//!   at each depth. Where the declared block goes under the uncut carried
//!   stock, the column starts at the underside of that stock: the material from
//!   there down is declared, and no earlier setup had it to cut. The underside
//!   of a convex stock is convex, so the proof above holds for it.
//! - **Between two layers of the carried stock is a gap too** (#9199,
//!   `declared_layers`): an open channel is a hollow after a side-on turn. The
//!   column then starts at the top of the highest such material.
//! - **A declared stock that is not surely closed is its solid outer box** (#9293). A
//!   mesh with a missing face, or with a face and its copy, does not tell where its
//!   material is: each count of its surfaces or walls has a form that reads as air.
//!   The caller tells if the stock is closed, and gives its bodies.
//! - **Only a gap changes.** Each other column keeps the cuts of the earlier
//!   setups, and a gap keeps the higher one of the two tops.

use super::declared_layers::{is_same, uncovered_tops};
use super::dexel::Dexel;
use crate::geometry::{Point3, Triangle, cube};

/// The slack of a rim, mm: over the noise of a turned corner.
const RIM: f64 = 2e-6;
/// The least height of a gap, mm: float noise, never material.
const LEVEL: f64 = 1e-6;
/// The slack of two undersides, mm: over the noise of a turned block. Under it
/// a tool that breaks through the carried stock would meet noise.
pub(super) const UNDER: f64 = 1e-5;

/// The top of the declared material in each column with a gap; `-inf`
/// elsewhere. It is the declared top, or the underside of the layer of the
/// carried stock that lies over that material.
#[derive(Debug, Clone)]
pub struct DeclaredGaps {
    tops: Vec<f64>,
}

impl DeclaredGaps {
    /// The gaps of `declared` over and under the uncut `carried` stock on the
    /// lattice of `dex`, all three in one frame. `None` without a gap. `bodies` are
    /// the closed bodies of `declared`, or `None` where it is not surely closed: it
    /// then reads as its solid outer box. The same mesh as `carried` has no gap.
    ///
    /// # Errors
    /// A point that is not a finite number, or a lattice with no columns.
    pub fn of(dex: &Dexel, declared: &[Triangle], bodies: Option<&[Vec<Triangle>]>, carried: &[Triangle]) -> Result<Option<Self>, String> {
        let Some((lo, hi)) = bounds(declared)? else { return Ok(None) };
        bounds(carried)?;
        let outer = [cube(lo, hi).facets.to_vec()];
        let (declared, bodies) = match bodies {
            Some(bodies) => (declared, bodies),
            None if is_same(declared, carried) => (declared, &[][..]),
            None => (&outer[0][..], &outer[..]),
        };
        let half = dex.cell * 0.5;
        if dex.nx == 0 || dex.ny == 0 || !(half.is_finite() && half > 0.0) {
            return Err("the stock grid has no columns".into());
        }
        let xs: Vec<f64> = (0..dex.nx).map(|i| dex.center(i, 0).x.clamp(lo.x, hi.x)).collect();
        let ys: Vec<f64> = (0..dex.ny).map(|j| dex.center(0, j).y.clamp(lo.y, hi.y)).collect();
        // The square of the column meets the bounds of the block.
        let meets = |i: usize, j: usize| {
            let c = dex.center(i, j);
            (c.x - xs[i]).abs() < half - LEVEL && (c.y - ys[j]).abs() < half - LEVEL
        };
        let (want, have) = (tops_at(declared, &xs, &ys), tops_at(carried, &xs, &ys));
        let (deep, under) = (bottoms_at(declared, &xs, &ys), bottoms_at(carried, &xs, &ys));
        let between = uncovered_tops(declared, bodies, carried, &xs, &ys);
        // The top of the declared material that the carried stock does not have.
        let gap = |k: usize| {
            let inner = between.as_ref().map_or(f64::NEG_INFINITY, |b| b[k]);
            if want[k] > have[k] + LEVEL {
                Some(want[k])
            } else if inner.is_finite() {
                Some(inner)
            } else {
                (deep[k] < under[k] - UNDER).then(|| want[k].min(under[k]))
            }
        };
        let mut tops = vec![f64::NEG_INFINITY; want.len()];
        let mut any = false;
        for j in 0..dex.ny {
            for i in 0..dex.nx {
                let Some(top) = gap(i + j * dex.nx).filter(|_| meets(i, j)) else { continue };
                any = true;
                for b in j.saturating_sub(1)..(j + 2).min(dex.ny) {
                    for a in i.saturating_sub(1)..(i + 2).min(dex.nx) {
                        // Also past the side of the block: the readers take column
                        // centres, and a disc just in the side holds none inside.
                        let n = a + b * dex.nx;
                        tops[n] = tops[n].max(top);
                    }
                }
            }
        }
        Ok(any.then_some(Self { tops }))
    }

    /// The gaps with these tops, one for each column (`touched_gaps`).
    pub(super) fn from_tops(tops: Vec<f64>) -> Self {
        Self { tops }
    }

    /// These gaps and those of `other`, the higher top in each column (#9212: a
    /// path that is cut at more than one place).
    ///
    /// # Errors
    /// Gaps of a different grid.
    pub fn and(mut self, other: &Self) -> Result<Self, String> {
        if self.tops.len() != other.tops.len() {
            return Err("the gaps are on different grids".into());
        }
        self.tops.iter_mut().zip(&other.tops).for_each(|(t, o)| *t = t.max(*o));
        Ok(self)
    }

    /// `left` (what all the operations ahead leave of the carried stock) with
    /// the declared material in the gaps. `cut` takes the operations of the
    /// setup itself from that material: no earlier setup had it.
    ///
    /// # Errors
    /// The refusal of `cut`, or a grid that is not the one of [`Self::of`].
    pub fn fill(&self, left: &Dexel, cut: impl FnOnce(Dexel) -> Result<Dexel, String>) -> Result<Dexel, String> {
        let off = || "the declared stock and the carried stock are on different grids".to_owned();
        if self.tops.len() != left.nx * left.ny {
            return Err(off());
        }
        let own = cut(left.with_tops(&self.tops))?;
        if (own.nx, own.ny) != (left.nx, left.ny) {
            return Err(off());
        }
        let tops: Vec<f64> = (0..self.tops.len())
            .map(|k| {
                let (t, o) = (left.top_at(k), own.top_at(k));
                // A top that is not a number stays one: the reader refuses it.
                if self.tops[k] == f64::NEG_INFINITY || t.is_nan() { t } else if o.is_nan() { o } else { t.max(o) }
            })
            .collect();
        Ok(left.with_tops(&tops))
    }
}

impl Dexel {
    /// This lattice with the column tops `tops`, and nothing else: no cut
    /// records, and no section of a laid bar. That section reads a column
    /// beside the bar as air at each height, and a block that is declared
    /// over the bar has material there.
    #[must_use]
    pub fn with_tops(&self, tops: &[f64]) -> Self {
        let mut out = self.clone();
        out.laid = None;
        // A tile without cells stands at `stock_z`: raise it first, then write
        // each column.
        out.stock_z = tops.iter().copied().filter(|t| t.is_finite()).fold(self.stock_z, f64::max);
        for (k, t) in tops.iter().enumerate() {
            out.set(k, *t);
        }
        out
    }
}

/// The bounds of `facets`; `None` for none.
pub(super) fn bounds(facets: &[Triangle]) -> Result<Option<(Point3, Point3)>, String> {
    let mut b: Option<(Point3, Point3)> = None;
    for p in facets.iter().flat_map(|f| [f.a, f.b, f.c]) {
        if !p.is_finite() {
            return Err("a point of a stock is not a finite number".into());
        }
        let (l, h) = b.unwrap_or((p, p));
        b = Some((
            Point3::new(l.x.min(p.x), l.y.min(p.y), l.z.min(p.z)),
            Point3::new(h.x.max(p.x), h.y.max(p.y), h.z.max(p.z)),
        ));
    }
    Ok(b)
}

/// The highest Z of `facets` over each point (`xs[i]`, `ys[j]`), row by row;
/// `-inf` over none. `xs` and `ys` do not descend. A point on the rim of a
/// facet is over it.
fn tops_at(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<f64> {
    let mut out = vec![f64::NEG_INFINITY; xs.len() * ys.len()];
    crossings(facets, xs, ys, |k, z, _| out[k] = out[k].max(z));
    out
}

/// Each crossing of `facets` with the vertical line at each point (`xs[i]`,
/// `ys[j]`): the column `i + j * xs.len()`, the Z, and if the winding of the
/// facet is counterclockwise seen from +Z.
pub(super) fn crossings(facets: &[Triangle], xs: &[f64], ys: &[f64], mut met: impl FnMut(usize, f64, bool)) {
    let span = |v: &[f64], lo: f64, hi: f64| v.partition_point(|x| *x < lo - RIM)..v.partition_point(|x| *x <= hi + RIM);
    for f in facets {
        let (a, b, c) = (f.a, f.b, f.c);
        let det = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        // A wall has no top of its own: the facets beside it have its rim.
        if det.abs() < 1e-12 {
            continue;
        }
        let (z0, z1) = (a.z.min(b.z).min(c.z), a.z.max(b.z).max(c.z));
        let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| (p, q, (q.x - p.x).hypot(q.y - p.y)));
        for j in span(ys, a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y)) {
            for i in span(xs, a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x)) {
                let (x, y) = (xs[i], ys[j]);
                let inside = edges.iter().all(|(p, q, len)| {
                    ((q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x)) * det.signum() >= -RIM * len
                });
                if !inside {
                    continue;
                }
                let u = ((x - a.x) * (c.y - a.y) - (y - a.y) * (c.x - a.x)) / det;
                let v = ((b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)) / det;
                let z = (a.z + u * (b.z - a.z) + v * (c.z - a.z)).clamp(z0, z1);
                met(i + j * xs.len(), z, det > 0.0);
            }
        }
    }
}

/// The lowest Z of `facets` over each point, as [`tops_at`]; `+inf` over none.
fn bottoms_at(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<f64> {
    let down = |p: Point3| Point3::new(p.x, p.y, -p.z);
    let mirrored: Vec<Triangle> = facets.iter().map(|f| Triangle::new(down(f.a), down(f.b), down(f.c))).collect();
    tops_at(&mirrored, xs, ys).into_iter().map(|z| -z).collect()
}

#[cfg(test)]
#[path = "declared_gaps_tests.rs"]
mod tests;
