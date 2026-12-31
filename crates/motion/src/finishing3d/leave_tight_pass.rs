//! #8072: the two things that `leave_tight` reads the model against. The
//! finished pass, as ball-centre pieces in an XY grid that answers how near
//! the pass comes to a point, exactly. And the lattice of columns that the
//! model's upper surface is read on.
//!
//! Provenance: our own; the grid search by growing rings is the textbook
//! nearest-neighbour search on a uniform grid. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

/// Most columns of the lattice; past it the lattice gets coarser.
const MAX_COLUMNS: f64 = 250_000.0;

/// The cutting moves of the pass as ball-centre pieces, binned by XY.
pub(super) struct Pass {
    pub(super) cells: Bins,
    pieces: Vec<(Point3, Point3)>,
    /// No piece is longer than this, seen from above.
    longest: f64,
}

impl Pass {
    /// `None` for a path that cuts nothing or has a point that is no number.
    /// `reach` is the size of a cell: the distance that is asked most.
    pub(super) fn of(path: &Toolpath, r: f64, reach: f64) -> Option<Self> {
        let up = |p: Point3| Point3::new(p.x, p.y, p.z + r);
        let mut pieces = Vec::new();
        for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
            for (a, b) in m.segments3(1.0e-3) {
                let (a, b) = (up(a), up(b));
                let n = ((b.x - a.x).hypot(b.y - a.y) / r).ceil().max(1.0);
                if !n.is_finite() {
                    return None;
                }
                let at = |k: f64| Point3::new(a.x + (b.x - a.x) * k / n, a.y + (b.y - a.y) * k / n, a.z + (b.z - a.z) * k / n);
                pieces.extend((0..n as usize).map(|k| (at(k as f64), at(k as f64 + 1.0))));
            }
        }
        let cells = Bins::of(&pieces, reach)?;
        Some(Self { cells, pieces, longest: r })
    }

    /// What the pass keeps on `q`: the distance from `q` to the nearest ball
    /// of the pass. It is exact when it is more than `enough` and no more
    /// than `limit`: the search stops at the first ball that keeps `enough`
    /// or less, and when no ball keeps `limit` or less (the answer is then
    /// more than `limit`, and may be endless).
    ///
    /// The cells are read in rings about the cell of `q`. A piece whose
    /// middle lies past ring `k` is farther from `q` than `k` cells less
    /// half a piece, so the search ends when the nearest piece found is
    /// nearer than that.
    pub(super) fn kept(&self, q: Point3, r: f64, enough: f64, limit: f64) -> f64 {
        let b = &self.cells;
        let (ci, cj) = (b.signed(q.x - b.x0), b.signed(q.y - b.y0));
        let (nx, ny) = (b.nx as i64, b.ny as i64);
        // The first ring that meets the grid, and the last.
        let outside = |c: i64, n: i64| (-c).max(c - (n - 1)).max(0);
        let (first, last) = (outside(ci, nx).max(outside(cj, ny)), ci.max(nx - 1 - ci).max(cj.max(ny - 1 - cj)));
        let mut best = f64::INFINITY;
        for k in first..=last {
            for j in (cj - k).max(0)..=(cj + k).min(ny - 1) {
                let whole = (j - cj).abs() == k;
                let mut i = (ci - k).max(0);
                while i <= (ci + k).min(nx - 1) {
                    if whole || (i - ci).abs() == k {
                        for &p in b.lists.get((j * nx + i) as usize).into_iter().flatten() {
                            let Some(&(a, c)) = self.pieces.get(p as usize) else { continue };
                            best = best.min(dist(nearest_on(q, a, c), q) - r);
                        }
                        i += 1;
                    } else {
                        i = ci + k; // the two ends of a row that the ring crosses
                    }
                }
            }
            if best <= enough || best.min(limit) + r <= k as f64 * b.cell - self.longest * 0.5 {
                break;
            }
        }
        best
    }
}

/// A uniform XY grid over the middles of the pieces.
pub(super) struct Bins {
    pub(super) x0: f64,
    pub(super) y0: f64,
    pub(super) x1: f64,
    pub(super) y1: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    lists: Vec<Vec<u32>>,
}

impl Bins {
    fn of(pieces: &[(Point3, Point3)], cell: f64) -> Option<Self> {
        let (x0, y0, x1, y1) = extent(pieces.iter().flat_map(|(a, b)| [a, b]))?;
        // A wide part under a tiny ball gets bigger cells, never too many.
        let cell = cell.max((x1 - x0).max(y1 - y0) / 1024.0);
        let count = |w: f64| (w / cell).floor() as usize + 1;
        let (nx, ny) = (count(x1 - x0), count(y1 - y0));
        let mut bins = Self { x0, y0, x1, y1, cell, nx, ny, lists: vec![Vec::new(); nx * ny] };
        for (i, (a, b)) in pieces.iter().enumerate() {
            let (ci, cj) = (bins.signed((a.x + b.x) * 0.5 - x0), bins.signed((a.y + b.y) * 0.5 - y0));
            let k = cj.clamp(0, ny as i64 - 1) as usize * nx + ci.clamp(0, nx as i64 - 1) as usize;
            if let (Some(list), Ok(i)) = (bins.lists.get_mut(k), u32::try_from(i)) {
                list.push(i);
            }
        }
        Some(bins)
    }

    /// The cell of the offset `v` from the grid's corner; it may lie outside.
    fn signed(&self, v: f64) -> i64 {
        (v / self.cell).floor().clamp(-1.0e9, 1.0e9) as i64
    }
}

/// The model's upper surface under the pass, on a lattice of columns: each
/// column's highest point with the sky normal of its facet.
pub(super) fn columns(facets: &[Triangle], pass: &Pass, r: f64) -> Vec<(Point3, Point3)> {
    let b = &pass.cells;
    let Some((mx0, my0, mx1, my1)) = extent(facets.iter().flat_map(|t| [&t.a, &t.b, &t.c])) else { return Vec::new() };
    let (x0, y0, x1, y1) = (mx0.max(b.x0 - r), my0.max(b.y0 - r), mx1.min(b.x1 + r), my1.min(b.y1 + r));
    if !(x0 < x1 && y0 < y1) {
        return Vec::new();
    }
    let h = (r * 0.25).max(((x1 - x0) * (y1 - y0) / MAX_COLUMNS).sqrt());
    let (nx, ny) = (((x1 - x0) / h).ceil() as usize, ((y1 - y0) / h).ceil() as usize);
    let mut out: Vec<Option<(Point3, Point3)>> = vec![None; nx * ny];
    // The columns stand in the middle of their cells.
    let span = |lo: f64, hi: f64, o: f64, n: usize| (((lo - o) / h - 0.5).ceil().max(0.0) as usize, (((hi - o) / h - 0.5).floor() + 1.0).clamp(0.0, n as f64) as usize);
    for t in facets {
        let n = t.normal();
        let n = if n.z < 0.0 { Point3::new(-n.x, -n.y, -n.z) } else { n };
        if !(n.is_finite() && n.z > 1.0e-6) {
            continue; // a wall has no column of its own
        }
        let edges = [(t.a, t.b), (t.b, t.c), (t.c, t.a)];
        let turn = if (t.b.x - t.a.x) * (t.c.y - t.a.y) >= (t.b.y - t.a.y) * (t.c.x - t.a.x) { 1.0 } else { -1.0 };
        let (i0, i1) = span(t.a.x.min(t.b.x).min(t.c.x), t.a.x.max(t.b.x).max(t.c.x), x0, nx);
        let (j0, j1) = span(t.a.y.min(t.b.y).min(t.c.y), t.a.y.max(t.b.y).max(t.c.y), y0, ny);
        for j in j0..j1 {
            for i in i0..i1 {
                let (x, y) = (x0 + (i as f64 + 0.5) * h, y0 + (j as f64 + 0.5) * h);
                if edges.iter().any(|(p, q)| turn * ((q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x)) < 0.0) {
                    continue;
                }
                let z = t.a.z - (n.x * (x - t.a.x) + n.y * (y - t.a.y)) / n.z;
                if let Some(slot) = out.get_mut(j * nx + i)
                    && slot.is_none_or(|(p, _)| z > p.z)
                {
                    *slot = Some((Point3::new(x, y, z), n));
                }
            }
        }
    }
    out.into_iter().flatten().collect()
}

/// The XY box of the points; `None` for no point, or one that is no number.
pub(super) fn extent<'a>(points: impl Iterator<Item = &'a Point3>) -> Option<(f64, f64, f64, f64)> {
    let mut b = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        if !p.is_finite() {
            return None;
        }
        b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y));
    }
    (b.0 <= b.2).then_some(b)
}

pub(super) fn dist(a: Point3, b: Point3) -> f64 {
    let (x, y, z) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (x * x + y * y + z * z).sqrt()
}

/// The point of the segment `a`-`b` nearest to `q`.
pub(super) fn nearest_on(q: Point3, a: Point3, b: Point3) -> Point3 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let l2 = dx * dx + dy * dy + dz * dz;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy + (q.z - a.z) * dz) / l2).clamp(0.0, 1.0) } else { 0.0 };
    Point3::new(a.x + dx * t, a.y + dy * t, a.z + dz * t)
}
