//! A height field that is nowhere under a solid (#10179): each cell has the highest point of the mesh over any part of the cell, where
//! [`Dexel::from_facets`] reads the centre. A fin between two centres, a wall inside a cell and the rim of a round are in it. With
//! the sure cuts of `sure.rs` it stays an upper bound, so air over it is air.
//!
//! Provenance: plane geometry, our own code: two convex outlines are apart when a line along one of their sides parts them.

use super::dexel::Dexel;
use super::kernel::{MAX_CELLS_PER_AXIS, StockError, cells_across};
use crate::geometry::{Point3, Triangle};

/// Two outlines that share less than this are apart, mm: a wall on the line between two cells is in none of them.
const TOUCH: f64 = 1e-9;

impl Dexel {
    /// The field over `facets` that holds the whole solid; air where no part of a cell is under a facet.
    ///
    /// # Errors
    /// As [`Dexel::from_facets`].
    pub fn covering(facets: &[Triangle], cell: f64) -> Result<Self, StockError> {
        let bad = |why: &str| StockError::Invalid(why.into());
        if !(cell.is_finite() && cell > 0.0) {
            return Err(bad("the cell of a covering field must be finite and positive"));
        }
        let corners = || facets.iter().flat_map(|t| [t.a, t.b, t.c]);
        if !corners().all(|p| p.is_finite()) {
            return Err(bad("stock mesh has a non-finite vertex"));
        }
        let of = |pick: fn(&Point3) -> f64| corners().map(|p| pick(&p)).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let (x, y, z) = (of(|p| p.x), of(|p| p.y), of(|p| p.z));
        if !(x.1 > x.0 && y.1 > y.0) {
            return Err(bad("stock mesh is empty or flat in XY: nothing to simulate against"));
        }
        let (x0, y0) = (x.0 - cell, y.0 - cell);
        let (nx, ny) = (cells_across(x.1 - x.0, cell) + 2, cells_across(y.1 - y.0, cell) + 2);
        if nx > MAX_CELLS_PER_AXIS || ny > MAX_CELLS_PER_AXIS {
            return Err(StockError::Invalid(format!("grid would be {nx}x{ny} cells; at most {MAX_CELLS_PER_AXIS} per axis")));
        }
        let mut top = vec![f64::NEG_INFINITY; nx * ny];
        // The cells from `lo` to `hi`: the numbers are inside the box of the mesh, which the grid holds with a cell on each side.
        let span = |lo: f64, hi: f64, o: f64, n: usize| {
            let at = |v: f64| ((v - o) / cell).floor().clamp(0.0, n as f64 - 1.0) as usize;
            at(lo - TOUCH)..=at(hi + TOUCH)
        };
        for t in facets {
            let p = [t.a, t.b, t.c];
            let range = |pick: fn(&Point3) -> f64| p.iter().map(pick).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
            let ((ax, bx), (ay, by), high) = (range(|p| p.x), range(|p| p.y), range(|p| p.z).1);
            for iy in span(ay, by, y0, ny) {
                for ix in span(ax, bx, x0, nx) {
                    let k = ix + iy * nx;
                    let low = [x0 + ix as f64 * cell, y0 + iy as f64 * cell];
                    let Some(was) = top.get_mut(k).filter(|was| **was < high) else { continue };
                    if meets(&p, low, cell) {
                        *was = was.max(over(&p, low, cell).min(high));
                    }
                }
            }
        }
        Ok(Self::from_grid(x0, y0, cell, nx, ny, z.1, top))
    }
}

/// Does the outline of the triangle share more than its border with the cell whose low corner is `low`?
fn meets(p: &[Point3; 3], low: [f64; 2], cell: f64) -> bool {
    let apart = |n: [f64; 2]| {
        let long = n[0].hypot(n[1]);
        let of = |v: [f64; 2]| (v[0] * n[0] + v[1] * n[1]) / long;
        let ends = |vs: &[f64]| vs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        let tri = ends(&p.map(|p| of([p.x, p.y])));
        let square = ends(&[[0.0, 0.0], [cell, 0.0], [0.0, cell], [cell, cell]].map(|d| of([low[0] + d[0], low[1] + d[1]])));
        // An edge that is a point in the plane has no side.
        long > 0.0 && (tri.1 <= square.0 + TOUCH || tri.0 >= square.1 - TOUCH)
    };
    let edge = |a: &Point3, b: &Point3| [a.y - b.y, b.x - a.x];
    ![[1.0, 0.0], [0.0, 1.0], edge(&p[0], &p[1]), edge(&p[1], &p[2]), edge(&p[2], &p[0])].into_iter().any(apart)
}

/// The highest point of the plane of the triangle over the cell. No bound for a plane that stands upright.
fn over(p: &[Point3; 3], low: [f64; 2], cell: f64) -> f64 {
    let [a, b, c] = p;
    let det = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let at = |x: f64, y: f64| {
        let u = ((x - a.x) * (c.y - a.y) - (y - a.y) * (c.x - a.x)) / det;
        let v = ((b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)) / det;
        a.z + u * (b.z - a.z) + v * (c.z - a.z)
    };
    let high = [(0.0, 0.0), (cell, 0.0), (0.0, cell), (cell, cell)].map(|(x, y)| at(low[0] + x, low[1] + y)).into_iter().fold(f64::NEG_INFINITY, f64::max);
    if det.abs() > f64::EPSILON && high.is_finite() { high } else { f64::INFINITY }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::cube;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    /// The top of the field over a place.
    fn at(d: &Dexel, x: f64, y: f64) -> f64 {
        d.col(crate::geo2d::Point2::new(x, y)).map_or(f64::NEG_INFINITY, |k| d.top_at(k))
    }

    #[test]
    fn a_fin_between_two_centres_is_in_the_field() {
        let mut solid = cube(p(0.0, 0.0, 0.0), p(10.0, 10.0, 1.0)).facets.to_vec();
        solid.extend(cube(p(4.05, 0.0, 0.0), p(4.15, 10.0, 9.0)).facets.iter().copied());
        let (centre, cover) = (Dexel::from_facets(&solid, 1.0).expect("a field"), Dexel::covering(&solid, 1.0).expect("a field"));
        assert_eq!(at(&centre, 4.1, 5.0), 1.0, "fixture: no centre is in the fin");
        assert_eq!(at(&cover, 4.1, 5.0), 9.0);
        assert_eq!((at(&cover, 3.5, 5.0), at(&cover, 5.5, 5.0)), (1.0, 1.0), "the cells beside it are not raised");
        // A wall on the line between two cells is not in the cell of air.
        assert_eq!(at(&cover, -0.5, 5.0), f64::NEG_INFINITY);
        assert_eq!(at(&cover, 10.5, 5.0), f64::NEG_INFINITY);
    }

    /// Each point of each triangle is at or under the field, on a solid with slopes and with sides that no cell line follows.
    #[test]
    fn no_point_of_the_solid_is_over_the_field() {
        let ring: Vec<Point3> = (0..7).map(|k| f64::from(k) * std::f64::consts::TAU / 7.0).map(|a| p(8.3 * a.cos() + 0.21, 6.1 * a.sin(), 2.0)).collect();
        let tip = p(1.7, -0.9, 7.7);
        let solid: Vec<Triangle> = (0..7).map(|k| Triangle { a: ring[k], b: ring[(k + 1) % 7], c: tip }).collect();
        for cell in [0.17, 0.9, 2.3] {
            let field = Dexel::covering(&solid, cell).expect("a field");
            for t in &solid {
                for (i, j) in (0..40).flat_map(|i| (0..40 - i).map(move |j| ((f64::from(i) + 0.3) / 41.0, (f64::from(j) + 0.3) / 41.0))) {
                    let of = |a: f64, b: f64, c: f64| a + i * (b - a) + j * (c - a);
                    let q = p(of(t.a.x, t.b.x, t.c.x), of(t.a.y, t.b.y, t.c.y), of(t.a.z, t.b.z, t.c.z));
                    assert!(at(&field, q.x, q.y) >= q.z - 1e-6, "cell {cell}: {q:?}");
                }
            }
        }
    }

    #[test]
    fn a_mesh_with_no_shape_is_refused() {
        assert!(Dexel::covering(&[], 1.0).is_err());
        assert!(Dexel::covering(&cube(p(0.0, 0.0, 0.0), p(1.0, 1.0, 1.0)).facets, f64::NAN).is_err());
        assert!(Dexel::covering(&cube(p(0.0, 0.0, 0.0), p(1.0, f64::NAN, 1.0)).facets, 1.0).is_err());
        assert!(Dexel::covering(&cube(p(0.0, 0.0, 0.0), p(1e9, 1.0, 1.0)).facets, 0.1).is_err());
    }
}
