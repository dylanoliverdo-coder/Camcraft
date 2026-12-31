//! #7370: the highest column that a set of capsules (the tool's disc along
//! the chords of a plan) can meet. Each capsule tests only the cells near
//! it, so the cost follows the path and not its box. Provenance: our own
//! design notes; the distance of a point to a segment is standard
//! computational geometry. No vendor material.

use super::{Columns, ProgramAhead, StockAtStart};
use crate::geo2d::Point2;

/// The disc of radius `r` swept along the segment from `a` to `b`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capsule {
    pub a: Point2,
    pub b: Point2,
    pub r: f64,
}

/// The read of one set of capsules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SweptTop {
    /// The highest column that a capsule can meet.
    Top(f64),
    /// No column was read, or a column has no verdict: unknown, never air.
    NoReading,
    /// The capsules cover more than [`MAX_ROWS`] rows.
    TooLong,
}

/// The most grid rows one read takes over all its capsules: a bound of
/// its time.
pub const MAX_ROWS: usize = 50_000_000;

/// The highest column of `dex` that a capsule can meet: every cell whose
/// centre lies within one cell diagonal of a capsule, the law of
/// [`super::region_top`]. The grid's columns outside its lattice do not
/// count, as there. A capsule meets each row in one interval, so the cost
/// follows the rows of the capsules, and each cell is read once.
pub fn swept_top(capsules: &[Capsule], dex: &Columns<'_>) -> SweptTop {
    swept_top_within(capsules, dex, MAX_ROWS)
}

pub(super) fn swept_top_within(capsules: &[Capsule], dex: &Columns<'_>, max_rows: usize) -> SweptTop {
    let (cell, o, nx, ny) = (dex.cell(), dex.origin(), dex.nx(), dex.ny());
    let pad = cell * std::f64::consts::SQRT_2;
    let good = |c: &Capsule| [c.a.x, c.a.y, c.b.x, c.b.y, c.r + pad].into_iter().all(f64::is_finite) && c.r >= 0.0;
    if !(cell > 0.0 && capsules.iter().all(good)) {
        return SweptTop::NoReading;
    }
    // The cells whose centres lie in `lo..=hi`; the rounding keeps a cell.
    let span = |lo: f64, hi: f64, origin: f64, n: usize| {
        let first = ((lo - origin) / cell - 0.5 - 1e-6).ceil().clamp(0.0, n as f64) as usize;
        let last = ((hi - origin) / cell - 0.5 + 1e-6).floor() + 1.0;
        first..last.clamp(0.0, n as f64) as usize
    };
    let rows = |c: &Capsule| span(c.a.y.min(c.b.y) - c.r - pad, c.a.y.max(c.b.y) + c.r + pad, o.y, ny);
    // The cost first: a read that is too long reads no cell.
    let count = capsules.iter().try_fold(0_usize, |sum, c| sum.checked_add(rows(c).len()).filter(|n| *n <= max_rows));
    if count.is_none() {
        return SweptTop::TooLong;
    }
    // How many capsules start (+) and end (-) at each cell of a row.
    let stride = nx + 1;
    let mut edges = vec![0_i32; stride.saturating_mul(ny)];
    for c in capsules {
        for iy in rows(c) {
            let y = dex.center(0, iy).y;
            if let Some((lo, hi)) = interval(c, c.r + pad, y) {
                let xs = span(lo, hi, o.x, nx);
                if !xs.is_empty() {
                    edges[iy * stride + xs.start] += 1;
                    edges[iy * stride + xs.end] -= 1;
                }
            }
        }
    }
    let mut top: Option<f64> = None;
    for (iy, row) in edges.chunks_exact(stride).enumerate() {
        let mut open = 0;
        for (ix, edge) in row.iter().enumerate().take(nx) {
            open += edge;
            if open > 0 {
                let z = dex.top_at(ix, iy);
                if z.is_nan() {
                    return SweptTop::NoReading;
                }
                top = Some(top.map_or(z, |a| a.max(z)));
            }
        }
    }
    top.filter(|z| z.is_finite()).map_or(SweptTop::NoReading, SweptTop::Top)
}

/// The X interval of the row `y` within `reach` of the segment of `c`:
/// the hull of what the row takes of the two end discs and of the four
/// sides of the rectangle between them (the capsule is convex).
fn interval(c: &Capsule, reach: f64, y: f64) -> Option<(f64, f64)> {
    let mut hull: Option<(f64, f64)> = None;
    let mut add = |lo: f64, hi: f64| hull = Some(hull.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
    for end in [c.a, c.b] {
        let half2 = reach * reach - (y - end.y) * (y - end.y);
        // A row that the rounding puts a hair past the disc touches it.
        if half2 >= -1e-9 {
            let half = half2.max(0.0).sqrt();
            add(end.x - half, end.x + half);
        }
    }
    let (dx, dy) = (c.b.x - c.a.x, c.b.y - c.a.y);
    let len = dx.hypot(dy);
    if len > 0.0 {
        let (nx, ny) = (-dy / len * reach, dx / len * reach);
        let quad = [(c.a.x + nx, c.a.y + ny), (c.b.x + nx, c.b.y + ny), (c.b.x - nx, c.b.y - ny), (c.a.x - nx, c.a.y - ny)];
        for k in 0..4 {
            let (p, q) = (quad[k], quad[(k + 1) % 4]);
            let (lo, hi) = (p.1.min(q.1), p.1.max(q.1));
            if y >= lo && y <= hi {
                // A side along the row gives its two ends.
                let t = if hi > lo { (y - p.1) / (q.1 - p.1) } else { 0.0 };
                let x = p.0 + (q.0 - p.0) * t;
                add(x, x);
                if hi <= lo {
                    add(q.0, q.0);
                }
            }
        }
    }
    hull
}

impl<P: ProgramAhead> StockAtStart<P> {
    /// [`swept_top`] on the grid that the program ahead leaves standing.
    /// [`SweptTop::NoReading`] when no grid can be read.
    pub fn swept_top(&mut self, capsules: &[Capsule]) -> SweptTop {
        self.left().map_or(SweptTop::NoReading, |d| swept_top(capsules, &Columns::of_grid(d)))
    }
}

#[cfg(test)]
#[path = "swept_top_tests.rs"]
mod tests;
