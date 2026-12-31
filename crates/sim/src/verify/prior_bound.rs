//! #7104: block maxima of the prior grid's column tops, so the prior
//! acquittal of law (c) can clear a wide band's disc with a few block
//! reads before it reads the disc cell by cell (`prior::prior_surface`).
//!
//! Provenance: a block (tile) maximum is the coarse level of the common
//! max-pyramid; our own code, no vendor material.
//!
//! The bound is an upper bound of `prior_surface(dex, q, r)` and is given
//! only where that reading is a number: q's own cell is a column (so the
//! reading starts from a column) and no block it covers holds a top that
//! is not a number (NaN is read as +inf, which clears nothing). A band
//! over the bound is over the reading, so the acquittal is the same; a
//! band under it is read cell by cell, as before.

use crate::geo2d::Point2;
use crate::stock_sim::Columns;

/// The block side in cells.
const B: usize = 4;

/// The highest column top of each `B` x `B` block of the column grid.
pub(super) struct BlockMax {
    nbx: usize,
    max: Vec<f64>,
}

impl BlockMax {
    /// Only the grid arm, whose tops are stored (the field arm marches
    /// each column: building the blocks would cost every march).
    pub(super) fn new(dex: &Columns<'_>) -> Option<Self> {
        dex.grid()?;
        let (nx, ny) = (dex.nx(), dex.ny());
        let (nbx, nby) = (nx.div_ceil(B), ny.div_ceil(B));
        let mut max = vec![f64::NEG_INFINITY; nbx.checked_mul(nby)?];
        for iy in 0..ny {
            for ix in 0..nx {
                let z = dex.top_at(ix, iy);
                let z = if z.is_nan() { f64::INFINITY } else { z };
                if let Some(m) = max.get_mut(iy / B * nbx + ix / B) {
                    *m = m.max(z);
                }
            }
        }
        Some(Self { nbx, max })
    }

    /// An upper bound of `prior_surface(dex, q, r)`, or `None` where that
    /// reading may not be a number. The reading visits q's own cell and the
    /// cells whose centre lies within `r` of q; a block is read when the box
    /// of its cell centres comes within `r` of q (so it holds every visited
    /// cell), plus q's own block.
    pub(super) fn bound(&self, dex: &Columns<'_>, q: Point2, r: f64) -> Option<f64> {
        let cell = dex.cell();
        if !(r.is_finite() && r >= 0.0 && cell > 0.0) {
            return None;
        }
        let (qx, qy) = dex.col(q)?;
        // A hair wider than the reading's own test, so rounding at the rim
        // can only add a block, never drop a visited cell.
        let r = r * (1.0 + 1e-9) + 1e-9;
        let (nx, ny) = (dex.nx(), dex.ny());
        let o = dex.origin();
        // Centre of cell index i along one axis, and the span of a block's centres.
        let centre = |i: usize, o: f64| o + (i as f64 + 0.5) * cell;
        let span = |b: usize, n: usize, o: f64| (centre(b * B, o), centre(((b + 1) * B).min(n) - 1, o));
        let gap = |v: f64, (lo, hi): (f64, f64)| (lo - v).max(v - hi).max(0.0);
        let mut top = *self.max.get(qy / B * self.nbx + qx / B)?;
        for by in 0..ny.div_ceil(B) {
            let dy = gap(q.y, span(by, ny, o.y));
            if dy > r {
                continue;
            }
            let half = (r * r - dy * dy).max(0.0).sqrt();
            // Blocks whose centre span meets [q.x - half, q.x + half].
            let b0 = ((q.x - half - o.x) / cell - 0.5).floor().max(0.0) as usize / B;
            let b1 = (((q.x + half - o.x) / cell - 0.5).ceil().max(0.0) as usize / B).min(self.nbx.saturating_sub(1));
            for bx in b0..=b1 {
                if gap(q.x, span(bx, nx, o.x)) <= half {
                    top = top.max(*self.max.get(by * self.nbx + bx)?);
                }
            }
        }
        // Air under the whole disc is a reading too (#9342): `prior_surface`
        // gives `NEG_INFINITY` there. NaN and `INFINITY` give no bound.
        (top < f64::INFINITY).then_some(top)
    }
}

#[cfg(test)]
mod tests {
    use super::BlockMax;
    use crate::geo2d::Point2;
    use crate::stock_sim::{Columns, Dexel};
    use crate::verify::prior::prior_surface;

    /// A rough floor: every column at its own height, one NaN-free grid.
    fn rough() -> Dexel {
        let mut d = match Dexel::block(-20.0, -10.0, 23.0, 17.0, 25.0, 0.3) {
            Ok(d) => d,
            Err(e) => panic!("block: {e:?}"),
        };
        for iy in 0..d.ny {
            for ix in 0..d.nx {
                let c = d.center(ix, iy);
                let z = 10.0 + 5.0 * (c.x * 0.37).sin() * (c.y * 0.21).cos() + 0.001 * (ix * 7 % 13) as f64;
                if let Some(k) = d.col(c) {
                    d.lower(k, z);
                }
            }
        }
        d
    }

    /// Where the bound is given, the reading is a number and never above it;
    /// where a band clears the bound it clears the reading (the acquittal's
    /// test), on the grid's edges and past them too.
    #[test]
    fn the_block_bound_is_never_under_the_disc_reading() {
        let d = rough();
        let dex = Columns::of_grid(&d);
        let Some(b) = BlockMax::new(&dex) else { panic!("a grid has blocks") };
        let (mut given, mut tight) = (0usize, 0usize);
        for k in 0..4000u32 {
            let t = f64::from(k);
            let q = Point2::new(-24.0 + (t * 0.618_034).fract() * 52.0, -14.0 + (t * 0.414_214).fract() * 36.0);
            let r = [0.0, 0.1, 1.6, 5.0, 16.0][k as usize % 5];
            let Some(u) = b.bound(&dex, q, r) else { continue };
            given += 1;
            let Some(top) = prior_surface(&dex, q, r) else { panic!("bound {u} where the reading is none, {q:?} r {r}") };
            assert!(top <= u, "reading {top} over bound {u} at {q:?} r {r}");
            tight += usize::from(u - top < 0.5);
        }
        assert!(given > 2000 && tight > given / 4, "the bound is given and useful: {given} {tight}");
    }

    /// A column whose top is not a number gives no bound for any disc that
    /// covers it: the reading cannot be read there (`prior_surface` is
    /// `None`), so nothing may be acquitted on a bound (NaN reads +inf).
    #[test]
    fn an_unreadable_column_under_the_disc_gives_no_bound() {
        let mut d = rough();
        let Some(k) = d.col(Point2::new(4.0, 3.0)) else { panic!("on the grid") };
        d.set(k, f64::NAN);
        let dex = Columns::of_grid(&d);
        let Some(b) = BlockMax::new(&dex) else { panic!("a grid has blocks") };
        for (q, r) in [(Point2::new(4.0, 3.0), 0.0), (Point2::new(6.0, 3.0), 3.0), (Point2::new(-2.0, 9.0), 16.0)] {
            assert_eq!(prior_surface(&dex, q, r), None, "the reading at {q:?} r {r} meets the NaN column");
            assert_eq!(b.bound(&dex, q, r), None, "no bound at {q:?} r {r}");
        }
        // Far from it, both read as before.
        let far = Point2::new(-15.0, -5.0);
        assert!(prior_surface(&dex, far, 1.6).is_some() && b.bound(&dex, far, 1.6).is_some());
    }

    /// #9342: a grid of air with one standing column. Over the air the bound
    /// is the reading itself, and a column that is not a number still gives none.
    #[test]
    fn air_under_the_whole_disc_is_a_bound() {
        let d = rough();
        let Some(k) = d.col(Point2::new(4.0, 3.0)) else { panic!("on the grid") };
        let mut tops = vec![f64::NEG_INFINITY; d.nx * d.ny];
        let read = |tops: &[f64], q: Point2, r: f64| {
            let grid = d.with_tops(tops);
            let dex = Columns::of_grid(&grid);
            let Some(b) = BlockMax::new(&dex) else { panic!("a grid has blocks") };
            (b.bound(&dex, q, r), prior_surface(&dex, q, r))
        };
        let (air, near) = (Point2::new(-12.0, -4.0), Point2::new(6.0, 3.0));
        for (z, there) in [(12.0, Some(12.0)), (f64::NAN, None), (f64::INFINITY, None)] {
            tops[k] = z;
            assert_eq!(read(&tops, air, 5.0), (Some(f64::NEG_INFINITY), Some(f64::NEG_INFINITY)), "air, the column at {z}");
            assert_eq!(read(&tops, near, 3.0).0, there, "over the column at {z}");
        }
    }
}
