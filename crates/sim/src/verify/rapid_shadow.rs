//! The cells of a lattice that the raw stock stands over, for law (d6) (#9350): our own reading of a solid as the shadow of each of its facets; no vendor material consulted.
//!
//! An outline that is joined from slices ends inside the metal where the widest
//! line of the stock is between two slices: a leaning block, a round that lies.
//! Each facet has its shadow in full here, so no line is between two of them.
//! The shadow of a closed shell is the one of its solid.

use crate::geometry::Triangle;

/// Which cells the facets come over, row by row.
pub(super) struct Shadow {
    nx: usize,
    cells: Vec<bool>,
}

impl Shadow {
    /// On `nx` x `ny` cells of side `cell` from (`x0`, `y0`). The caller bounds
    /// the count. A facet with a number that is not finite is over each cell.
    pub(super) fn of(facets: &[Triangle], (x0, y0): (f64, f64), cell: f64, (nx, ny): (usize, usize)) -> Self {
        let mut cells = vec![false; nx.saturating_mul(ny)];
        for t in facets {
            // In cells from the origin.
            let p = [t.a, t.b, t.c].map(|p| ((p.x - x0) / cell, (p.y - y0) / cell));
            if !p.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
                cells.fill(true);
                break;
            }
            let (lo, hi) = ends(p.iter().map(|&(_, y)| y));
            for iy in first(lo)..past(hi).min(ny) {
                let (from, to) = in_row(&p, iy as f64);
                for ix in first(from)..past(to).min(nx) {
                    if let Some(c) = cells.get_mut(iy * nx + ix) {
                        *c = true;
                    }
                }
            }
        }
        Self { nx, cells }
    }

    /// Whether a facet is over a part of the cell.
    pub(super) fn covers(&self, ix: usize, iy: usize) -> bool {
        ix < self.nx && self.cells.get(iy * self.nx + ix).copied().unwrap_or(false)
    }
}

/// The first cell that a span from `lo` is in, and the one past its last. The
/// casts saturate: a span before the lattice is in no cell.
fn first(lo: f64) -> usize {
    lo.floor().max(0.0) as usize
}

fn past(hi: f64) -> usize {
    hi.ceil().max(0.0) as usize
}

fn ends(v: impl Iterator<Item = f64>) -> (f64, f64) {
    v.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

/// The ends in X of the part of the triangle `p` that is in the row from `y` to
/// `y` + 1: at its corners in the row, and where its edges go out of the row.
fn in_row(p: &[(f64, f64); 3], y: f64) -> (f64, f64) {
    let corners = p.iter().filter(|c| c.1 >= y && c.1 <= y + 1.0).map(|c| c.0);
    let crossings = (0..3).flat_map(|k| {
        let (a, b) = (p[k], p[(k + 1) % 3]);
        [y, y + 1.0].into_iter().filter_map(move |at| {
            let crosses = (a.1 < at) != (b.1 < at);
            crosses.then(|| a.0 + ((at - a.1) / (b.1 - a.1)).clamp(0.0, 1.0) * (b.0 - a.0))
        })
    });
    ends(corners.chain(crossings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    fn marked(p: [(f64, f64); 3], n: usize) -> Vec<(usize, usize)> {
        let at = |(x, y): (f64, f64)| Point3::new(x, y, x + y);
        let s = Shadow::of(&[Triangle::new(at(p[0]), at(p[1]), at(p[2]))], (0.0, 0.0), 1.0, (n, n));
        (0..n * n).map(|k| (k % n, k / n)).filter(|&(x, y)| s.covers(x, y)).collect()
    }

    /// Against a dense sample of many triangles: no cell with a point of the
    /// facet is missed, and each marked cell is near one.
    #[test]
    fn each_cell_under_a_facet_is_marked() {
        let n = 9;
        for k in 0..200 {
            let v = |s: f64| (f64::from(k) * s).sin() * 6.0 + 4.5;
            let p = [(v(1.1), v(2.3)), (v(3.7), v(0.7)), (v(5.3), v(1.9))];
            let got = marked(p, n);
            let mut near = vec![false; n * n];
            for i in 0..=150 {
                for j in 0..=150 - i {
                    let (u, w) = (f64::from(i) / 150.0, f64::from(j) / 150.0);
                    let q = |f: fn((f64, f64)) -> f64| f(p[0]) * (1.0 - u - w) + f(p[1]) * u + f(p[2]) * w;
                    let (x, y) = (q(|c| c.0), q(|c| c.1));
                    let inside = |v: f64| v > 1e-9 && v < n as f64 - 1e-9 && (v - v.round()).abs() > 1e-9;
                    if inside(x) && inside(y) {
                        assert!(got.contains(&(x as usize, y as usize)), "triangle {k}: ({x}, {y})");
                    }
                    for (dx, dy) in [(-0.1, -0.1), (0.1, -0.1), (0.1, 0.1), (-0.1, 0.1)] {
                        let (x, y) = (x + dx, y + dy);
                        if x >= 0.0 && y >= 0.0 && (x as usize) < n && (y as usize) < n {
                            near[y as usize * n + x as usize] = true;
                        }
                    }
                }
            }
            for (x, y) in got {
                assert!(near[y * n + x], "triangle {k}: the cell ({x}, {y}) is far from it");
            }
        }
    }

    #[test]
    fn a_facet_off_the_lattice_marks_nothing_and_one_with_no_number_marks_all() {
        assert_eq!(marked([(-5.0, 1.0), (-1.0, 1.0), (-1.0, 2.0)], 3), vec![]);
        assert_eq!(marked([(4.0, 1.0), (9.0, 1.0), (9.0, 2.0)], 3), vec![]);
        assert_eq!(marked([(1.0, 1.0), (2.0, 1.0), (2.0, 2.0)], 3), vec![(1, 1)], "an edge on the line of a cell");
        assert_eq!(marked([(f64::NAN, 1.0), (2.0, 1.0), (2.0, 2.0)], 2).len(), 4);
    }
}
