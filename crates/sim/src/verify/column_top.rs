//! Where the part ends over one XY point (#9327): the facets over the point, found through a uniform grid (Franklin 1989, "Uniform grids"), and the plane of the one that faces up - the vertical ray cast of computational-geometry textbooks on our own mesh.
//!
//! [`super::rest::Rest`] looks for the first cut plane whose section leaves a
//! point open. It halves the whole list of planes, and each step slices or reads
//! a section. Where the material over the point is one plain block, the sections
//! hold the point at each plane of the block and at no plane above it, so the
//! search has one answer and can start next to it. [`ColumnTops::over`] says
//! when that is so. It names no height where it is not sure: an overhang, a
//! second block, a point near an edge of a facet, an unreadable mesh.
//!
//! All this holds for one closed shell only ([`closed_shell`]): there a vertical
//! line through the point must cross a facet to get into the material. Walls with
//! no lids still give solid sections, with no facet over or under the points in
//! them, and walls with two sides have sections that can not be read. So each
//! other mesh, one of two bodies too, gets no [`ColumnTops`] at all.

use super::stock_top_shell::closed_shell;
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// A point nearer than this to the edge of a facet is not placed, mm. It is
/// far above the probes of the slicer (some millionths) and far below the
/// nudge of the boundary samples (0.05).
const EDGE: f64 = 1.0e-4;
/// Cells per axis at most.
const MAX_SIDE: usize = 256;
/// The grid files at most this many entries for each facet; a coarser grid
/// is taken until it does.
const FILED: usize = 16;

/// The material over one point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Over {
    /// No facet lies over or under the point. The mesh is one closed shell, so no
    /// section holds the point.
    Nothing,
    /// One block of material.
    Block { bottom: f64, top: f64 },
    /// Not one plain block, or too near an edge to say.
    Unsure,
}

pub(super) struct ColumnTops {
    facets: Vec<Triangle>,
    x0: f64,
    y0: f64,
    cell: f64,
    side: usize,
    cells: Vec<Vec<u32>>,
}

/// The XY box of `t`, grown by [`EDGE`].
fn span(t: &Triangle) -> [f64; 4] {
    [
        t.a.x.min(t.b.x).min(t.c.x) - EDGE,
        t.a.y.min(t.b.y).min(t.c.y) - EDGE,
        t.a.x.max(t.b.x).max(t.c.x) + EDGE,
        t.a.y.max(t.b.y).max(t.c.y) + EDGE,
    ]
}

impl ColumnTops {
    /// `None` for a mesh that is empty, not finite, not one closed shell, or too
    /// large to number.
    pub(super) fn new(facets: &[Triangle]) -> Option<Self> {
        u32::try_from(facets.len()).ok()?;
        let mut all = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for t in facets {
            if ![t.a, t.b, t.c].iter().all(|p| p.is_finite()) {
                return None;
            }
            let b = span(t);
            all = [all[0].min(b[0]), all[1].min(b[1]), all[2].max(b[2]), all[3].max(b[3])];
        }
        let width = (all[2] - all[0]).max(all[3] - all[1]);
        if !(width.is_finite() && width > 0.0 && closed_shell(facets)) {
            return None;
        }
        let mut side = ((facets.len() as f64).sqrt() as usize).clamp(1, MAX_SIDE);
        loop {
            let mut grid = Self { facets: Vec::new(), x0: all[0], y0: all[1], cell: width / side as f64, side, cells: Vec::new() };
            let filed: usize = facets.iter().map(|t| { let (x, y) = grid.range(t); x.len() * y.len() }).sum();
            if side > 1 && filed > FILED.saturating_mul(facets.len()) {
                side /= 2;
                continue;
            }
            let mut cells = vec![Vec::new(); side * side];
            for (k, t) in (0u32..).zip(facets) {
                let (xs, ys) = grid.range(t);
                for iy in ys {
                    for ix in xs.clone() {
                        if let Some(c) = cells.get_mut(iy * side + ix) {
                            c.push(k);
                        }
                    }
                }
            }
            grid.cells = cells;
            grid.facets = facets.to_vec();
            return Some(grid);
        }
    }

    /// The cell of `v` along one axis from `from`; it never decreases with `v`.
    fn at(&self, v: f64, from: f64) -> usize {
        (((v - from) / self.cell).max(0.0) as usize).min(self.side - 1)
    }

    fn range(&self, t: &Triangle) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let b = span(t);
        (self.at(b[0], self.x0)..self.at(b[2], self.x0) + 1, self.at(b[1], self.y0)..self.at(b[3], self.y0) + 1)
    }

    /// The material over `q`.
    pub(super) fn over(&self, q: Point2) -> Over {
        if !(q.x.is_finite() && q.y.is_finite()) {
            return Over::Unsure;
        }
        let list = self.cells.get(self.at(q.y, self.y0) * self.side + self.at(q.x, self.x0));
        let (mut top, mut bottom) = (None, None);
        for t in list.into_iter().flatten().filter_map(|&k| self.facets.get(k as usize)) {
            let b = span(t);
            if q.x < b[0] || q.x > b[2] || q.y < b[1] || q.y > b[3] {
                continue;
            }
            // Twice the signed area of (q, edge), over the edge's length: the
            // distance to each edge, positive inside a facet that faces up.
            let mut near = false;
            let (mut plus, mut minus) = (true, true);
            for (p, r) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
                let (ex, ey) = (r.x - p.x, r.y - p.y);
                let len = ex.hypot(ey);
                let d = if len > 0.0 { (ex * (q.y - p.y) - ey * (q.x - p.x)) / len } else { 0.0 };
                near |= d.abs() <= EDGE;
                plus &= d > -EDGE;
                minus &= d < EDGE;
            }
            if !plus && !minus {
                continue;
            }
            if near {
                return Over::Unsure;
            }
            let n = t.normal();
            let z = t.a.z - (n.x * (q.x - t.a.x) + n.y * (q.y - t.a.y)) / n.z;
            let side = if plus { &mut top } else { &mut bottom };
            if !z.is_finite() || side.replace(z).is_some() {
                return Over::Unsure;
            }
        }
        match (bottom, top) {
            (None, None) => Over::Nothing,
            (Some(bottom), Some(top)) if bottom < top => Over::Block { bottom, top },
            _ => Over::Unsure,
        }
    }
}

#[cfg(test)]
#[path = "column_top_tests.rs"]
pub(super) mod tests;
