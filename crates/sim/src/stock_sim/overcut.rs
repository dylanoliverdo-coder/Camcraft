//! How far a convicted gouge reaches INTO the part (#7192).
//!
//! Provenance: our own design, from the tolerance geometry of a
//! height-field (Z-map) comparison as the published dexel literature
//! states it - a column verdict measures error along Z only, so at a
//! vertical wall the normal error is the lateral one. Nothing from
//! vendor binaries or output.
//!
//! ## The law here
//!
//! The column verdict (`deviate`, `wall_slack`) charges a convicted
//! column `part top - sim top`: the height of the column it cut. On a
//! floor that IS the overcut. In a wall it is not: a drill 0.02 mm over
//! a through hole cuts a sliver of the hole wall, and the columns in the
//! sliver read the whole plate height - 11 mm for a 0.02 mm error. The
//! verdict (which cells convict, and so the post gate) stays the
//! column's; this measure only says how deep the worst one reaches.
//!
//! - **The reach of a column** is the smallest radius `r` around its
//!   centre at which some part top is at or below the column's cut
//!   (within `tol`, the slack law's own test) - the distance to where a
//!   cut that deep is legal - capped by the column's own depth. A floor
//!   gouge far from any edge reads its depth; a wall sliver reads its
//!   width.
//! - **Read on rings.** Each radius is sampled on sixteen directions,
//!   the radii growing by a quarter from `tol`; the reach is the first
//!   radius that finds a legal top. A ring can only miss a legal top,
//!   never invent one, so the measure never reads shallower than the
//!   ring step allows - it overstates by at most one step.
//! - **Deepest first, and stop early.** Columns are read in order of
//!   column depth; once the next column is no deeper than the worst
//!   reach found, none can beat it. A column whose ring at the worst
//!   reach already finds a legal top is skipped.

use super::deviate::Deviation;

use crate::geometry::{Point3, Triangle};

/// The worst reach into the part of the convicted columns, and where
/// it is (the column centre, at the sim's own cut top). Zero and `None`
/// when nothing is convicted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overcut {
    pub depth: f64,
    pub at: Option<Point3>,
}

/// Ring growth per step, and the directions on each ring.
const STEP: f64 = 1.25;
const DIRS: usize = 16;

/// Measure [`Overcut`] on the convicted columns of `dev`, whose lattice
/// starts at `(x0, y0)` with `dev`'s own cell. A column is convicted
/// when its deviation reads below `-dev.tol` (the slack law clamps an
/// absolved one to `-tol` or above).
#[must_use]
pub fn overcut(dev: &Deviation, x0: f64, y0: f64, facets: &[Triangle]) -> Overcut {
    let mut out = Overcut { depth: 0.0, at: None };
    if dev.gouge_cells == 0 || !(dev.cell.is_finite() && dev.cell > 0.0) || dev.cells_x == 0 {
        return out;
    }
    let tol = if dev.tol.is_finite() { dev.tol.max(0.0) } else { 0.0 };
    let mut cols: Vec<(f64, usize)> = dev
        .dev
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_finite() && **v < -tol)
        .map(|(k, v)| (-*v, k))
        .collect();
    if cols.is_empty() {
        return out;
    }
    cols.sort_by(|a, b| b.0.total_cmp(&a.0));
    let idx = TopIndex::new(facets);
    let start = if tol > 0.0 { tol } else { dev.cell * 0.01 };
    for (depth, k) in cols {
        if depth <= out.depth {
            break;
        }
        let (ix, iy) = (k % dev.cells_x, k / dev.cells_x);
        let cx = x0 + (ix as f64 + 0.5) * dev.cell;
        let cy = y0 + (iy as f64 + 0.5) * dev.cell;
        let top = idx.top(cx, cy);
        if !top.is_finite() {
            continue; // judged against no top here: nothing to measure
        }
        let sim = top - depth;
        let legal = |r: f64| {
            (0..DIRS).any(|i| {
                let a = std::f64::consts::TAU * i as f64 / DIRS as f64;
                idx.top(cx + r * a.cos(), cy + r * a.sin()) <= sim + tol
            })
        };
        let mut r = out.depth.max(start);
        let reach = loop {
            if r >= depth {
                break depth;
            }
            if legal(r) {
                break r;
            }
            r *= STEP;
        };
        if reach > out.depth {
            out = Overcut { depth: reach, at: Some(Point3::new(cx, cy, sim)) };
        }
    }
    out
}

/// The part's top at one XY point - the highest non-vertical facet over
/// it, `-inf` over none (air) - through a bucket grid over the facets'
/// plan extent, so a ring read costs one bucket, not the whole mesh.
struct TopIndex<'a> {
    facets: &'a [Triangle],
    x0: f64,
    y0: f64,
    size: f64,
    n: usize,
    buckets: Vec<Vec<usize>>,
}

impl<'a> TopIndex<'a> {
    fn new(facets: &'a [Triangle]) -> Self {
        let usable = |t: &Triangle| {
            let (a, b, c) = (t.a, t.b, t.c);
            a.is_finite() && b.is_finite() && c.is_finite() && det(t).abs() > f64::EPSILON
        };
        let (mut lo_x, mut lo_y, mut hi_x, mut hi_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut count = 0usize;
        for t in facets.iter().filter(|t| usable(t)) {
            count += 1;
            for q in [t.a, t.b, t.c] {
                lo_x = lo_x.min(q.x);
                lo_y = lo_y.min(q.y);
                hi_x = hi_x.max(q.x);
                hi_y = hi_y.max(q.y);
            }
        }
        let span = (hi_x - lo_x).max(hi_y - lo_y);
        if count == 0 || !span.is_finite() {
            return Self { facets, x0: 0.0, y0: 0.0, size: 1.0, n: 0, buckets: Vec::new() };
        }
        let n = ((count as f64).sqrt().ceil() as usize).clamp(1, 128);
        let size = (span / n as f64).max(1e-9);
        let mut buckets = vec![Vec::new(); n * n];
        let cell = |v: f64, o: f64| (((v - o) / size).floor().max(0.0) as usize).min(n - 1);
        for (i, t) in facets.iter().enumerate().filter(|(_, t)| usable(t)) {
            let (i0, i1) = (cell(t.a.x.min(t.b.x).min(t.c.x), lo_x), cell(t.a.x.max(t.b.x).max(t.c.x), lo_x));
            let (j0, j1) = (cell(t.a.y.min(t.b.y).min(t.c.y), lo_y), cell(t.a.y.max(t.b.y).max(t.c.y), lo_y));
            for j in j0..=j1 {
                for b in &mut buckets[j * n + i0..=j * n + i1] {
                    b.push(i);
                }
            }
        }
        Self { facets, x0: lo_x, y0: lo_y, size, n, buckets }
    }

    /// The highest facet over `(x, y)` - the barycentric test of
    /// `part_surface`, read at one point.
    fn top(&self, x: f64, y: f64) -> f64 {
        let mut z = f64::NEG_INFINITY;
        if self.n == 0 || !(x.is_finite() && y.is_finite()) {
            return z;
        }
        let (fx, fy) = ((x - self.x0) / self.size, (y - self.y0) / self.size);
        let edge = 1e-9 * self.n as f64;
        if fx < -edge || fy < -edge || fx > self.n as f64 + edge || fy > self.n as f64 + edge {
            return z;
        }
        let i = (fx.floor().max(0.0) as usize).min(self.n - 1);
        let j = (fy.floor().max(0.0) as usize).min(self.n - 1);
        let Some(list) = self.buckets.get(j * self.n + i) else {
            return z;
        };
        for t in list.iter().filter_map(|&k| self.facets.get(k)) {
            let (a, b, c) = (t.a, t.b, t.c);
            let d = det(t);
            let u = ((x - a.x) * (c.y - a.y) - (y - a.y) * (c.x - a.x)) / d;
            let v = ((b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)) / d;
            if u < -1e-9 || v < -1e-9 || u + v > 1.0 + 1e-9 {
                continue;
            }
            z = z.max(a.z + u * (b.z - a.z) + v * (c.z - a.z));
        }
        z
    }
}

fn det(t: &Triangle) -> f64 {
    (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.b.y - t.a.y) * (t.c.x - t.a.x)
}
