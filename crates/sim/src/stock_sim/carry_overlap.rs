//! Does a machined body meet itself when it is moved sideways (#9319)? Two parts that stand beside each other cannot, so a body that
//! does is one part.
//!
//! The columns of a carried body hold more than the true body at an edge, and never less. So one column is no proof: a patch of
//! columns is, where all of them are solid at one height in the two bodies.
//!
//! A column has one bottom and one top, and a part with two arms has air between them (#9331). There a second part can have its tongue.
//! So a height counts only where the uncut stock is solid too, and each arm is a layer by itself. The closed bodies of that stock are
//! read one by one, each with its own winding: a mesh can have one body outward and the next one inside out, and one winding for all
//! of them makes the air between two arms solid. The caller asks nothing of a body
//! whose hollows a turn filled (`Body::is_hull`): what was cut out of it is not known.
//!
//! Provenance: our own reading of the column body; no vendor material.

use super::carry::Body;
use super::declared_layers::sure_layers;
use crate::geometry::Triangle;

/// The least height that the two bodies have in common, mm.
const COMMON: f64 = 0.5;
/// The half side of a patch, in columns and at least in mm.
const PATCH: usize = 2;
const PATCH_MM: f64 = 1.0;
/// The most patches that one question reads.
const MOST: usize = 40_000;

/// The layers of one place, bottom and top. One that is not higher than [`COMMON`] proves nothing and is left out, and so is each one
/// after the three highest: a layer less is only a proof less.
#[derive(Clone, Copy, Default)]
struct Layers([Option<(f64, f64)>; 3]);

impl Layers {
    fn of(all: impl Iterator<Item = (f64, f64)>) -> Self {
        let mut out = Self::default();
        for (slot, l) in out.0.iter_mut().zip(all.filter(|(b, t)| t - b > COMMON)) {
            *slot = Some(l);
        }
        out
    }

    fn iter(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.0.iter().flatten().copied()
    }

    /// The heights that are in the two.
    fn and(&self, other: &Self) -> Self {
        Self::of(self.iter().flat_map(|a| other.iter().map(move |b| (a.0.max(b.0), a.1.min(b.1)))))
    }

    fn is_none(&self) -> bool {
        self.0[0].is_none()
    }
}

/// The heights that each patch of a body is solid in.
pub struct Solid {
    patches: Vec<Layers>,
    nx: usize,
    ny: usize,
    cell: f64,
}

impl Solid {
    /// `uncut`: the closed bodies of the stock that the body was cut from, in the frame of the body.
    #[must_use]
    pub fn of(body: &Body, uncut: &[Vec<Triangle>]) -> Self {
        let (nx, ny, cell) = (body.dex.nx, body.dex.ny, body.dex.cell);
        let half = if cell.is_finite() && cell > 0.0 { ((PATCH_MM / cell).ceil() as usize).max(PATCH) } else { usize::MAX };
        let columns = columns(body, uncut);
        // Of the columns `at - half` to `at + half`; a patch over the edge of the grid holds nothing.
        let patch = |of: &dyn Fn(usize) -> Layers, at: usize, len: usize| {
            if at < half || at.saturating_add(half) >= len {
                return Layers::default();
            }
            let mut all = of(at - half);
            for i in at - half + 1..=at + half {
                if all.is_none() {
                    break;
                }
                all = all.and(&of(i));
            }
            all
        };
        let along: Vec<Layers> = (0..nx * ny).map(|k| patch(&|i| columns[i + k / nx * nx], k % nx, nx)).collect();
        let patches = (0..nx * ny).map(|k| patch(&|j| along[k % nx + j * nx], k / nx, ny)).collect();
        Self { patches, nx, ny, cell }
    }

    /// Is a patch found that is solid in this body, and in this body moved by `v`? `false` is no proof that there is none.
    #[must_use]
    pub fn meets_itself(&self, v: [f64; 2]) -> bool {
        let shift = v.map(|x| (x / self.cell).round());
        if !shift.iter().all(|s| s.abs() < 1e9) {
            return false;
        }
        let step = ((self.patches.len() as f64 / MOST as f64).sqrt().ceil() as usize).max(1);
        let back = |at: usize, s: f64, len: usize| usize::try_from(at as i64 - s as i64).ok().filter(|i| *i < len);
        (0..self.ny).step_by(step).filter_map(|y| Some((y, back(y, shift[1], self.ny)?))).any(|(y, y0)| {
            (0..self.nx).step_by(step).filter_map(|x| Some((x, back(x, shift[0], self.nx)?))).any(|(x, x0)| {
                !self.patches[x + y * self.nx].and(&self.patches[x0 + y0 * self.nx]).is_none()
            })
        })
    }
}

/// The layers of each column of `body`: where the column has material, and the uncut stock has it at the centre of the column.
fn columns(body: &Body, uncut: &[Vec<Triangle>]) -> Vec<Layers> {
    let (nx, ny) = (body.dex.nx, body.dex.ny);
    let xs: Vec<f64> = (0..nx).map(|i| body.dex.center(i, 0).x).collect();
    let ys: Vec<f64> = (0..ny).map(|j| body.dex.center(0, j).y).collect();
    let mut out = vec![Layers::default(); nx * ny];
    for column in sure_layers(uncut, &xs, &ys).chunk_by(|a, b| a.0 == b.0) {
        let Some(k) = column.first().map(|l| l.0).filter(|k| !body.empty_at(*k)) else { continue };
        let stock = Layers::of(column.iter().map(|(_, top, bottom)| (*bottom, *top)));
        // A cavity that the exact read of a turn found; what it cannot read is no proof.
        let cut = body.material_spans_at(k).unwrap_or_default();
        let mass = Layers::of(std::iter::once((body.floor_at(k), body.dex.top_at(k))));
        out[k] = stock.and(&mass).and(&Layers::of(cut.into_iter().rev()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point3, cube};
    use crate::stock_sim::Dexel;

    fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
        cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2])).facets.to_vec()
    }

    /// A block of 40 x 40 x 20 that is cut away from X `end` on, and in a gap in X.
    fn solid(end: f64, gap: [f64; 2]) -> Solid {
        let dex = Dexel::block(0.0, 0.0, 40.0, 40.0, 20.0, 0.5).expect("a grid");
        let air = |k: usize| { let x = dex.center(k % dex.nx, k / dex.nx).x; x > end || x > gap[0] && x < gap[1] };
        let tops: Vec<f64> = (0..dex.nx * dex.ny).map(|k| if air(k) { f64::NEG_INFINITY } else { 20.0 }).collect();
        Solid::of(&Body::on_floor(dex.with_tops(&tops), 0.0), &[block([0.0; 3], [40.0, 40.0, 20.0])])
    }

    #[test]
    fn a_part_meets_itself_until_it_is_moved_by_its_width() {
        let none = [0.0, 0.0];
        for (end, by, one) in [(40.0, 30.0, true), (40.0, 41.0, false), (25.0, 20.0, true), (25.0, 24.5, false), (25.0, 26.0, false), (25.0, -20.0, true), (25.0, -26.0, false)] {
            assert_eq!(solid(end, none).meets_itself([by, 0.0]), one, "{end} wide, moved by {by}");
        }
        assert!(solid(25.0, none).meets_itself([0.0, 30.0]) && !solid(25.0, none).meets_itself([0.0, 40.0]));
        assert!(!solid(25.0, none).meets_itself([f64::NAN, 0.0]) && !solid(25.0, none).meets_itself([f64::INFINITY, 0.0]));
    }

    #[test]
    fn a_part_in_the_gap_of_another_one_does_not_meet_it() {
        // Two legs of 10 with a gap of 20: moved by 15 each leg stands in a gap or outside.
        assert!(!solid(40.0, [10.0, 30.0]).meets_itself([15.0, 0.0]));
        assert!(solid(40.0, [10.0, 30.0]).meets_itself([30.0, 0.0]), "one leg on the other one");
    }

    /// Two arms (Y0 to Y11, at Z0 to Z4 and Z26 to Z30), a web (Y11 to Y26) and a tongue (Y26 to Y37, Z13 to Z17): the tongue of one
    /// part goes between the arms of the next one, 27 away. Each of the four is a closed body, and each one can be inside out.
    #[test]
    fn a_tongue_between_two_arms_is_not_in_them() {
        let parts = [([0.0, 0.0, 0.0], [40.0, 11.0, 4.0]), ([0.0, 0.0, 26.0], [40.0, 11.0, 30.0]), ([0.0, 11.0, 0.0], [40.0, 26.0, 30.0]), ([0.0, 26.0, 13.0], [40.0, 37.0, 17.0])];
        let dex = Dexel::block(0.0, 0.0, 40.0, 37.0, 30.0, 0.5).expect("a grid");
        let at = |k: usize| { let y = dex.center(0, k / dex.nx).y; if y < 26.0 { (0.0, 30.0) } else { (13.0, 17.0) } };
        let tops: Vec<f64> = (0..dex.nx * dex.ny).map(|k| at(k).1).collect();
        let floors: Vec<f64> = (0..dex.nx * dex.ny).map(|k| at(k).0).collect();
        let body = Body::from_parts(dex.with_tops(&tops), floors, false).expect("a floor for each column");
        for inside_out in 0..16_u32 {
            let flipped = |i: usize, f: Vec<Triangle>| if (inside_out >> i) & 1 == 1 { f.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect() } else { f };
            let uncut: Vec<Vec<Triangle>> = parts.iter().enumerate().map(|(i, (lo, hi))| flipped(i, block(*lo, *hi))).collect();
            let part = Solid::of(&body, &uncut);
            assert!(!part.meets_itself([0.0, 27.0]) && !part.meets_itself([0.0, -27.0]), "two parts, {inside_out:04b}");
            assert!(part.meets_itself([0.0, 12.0]), "the web is in the web, {inside_out:04b}");
            assert!(part.meets_itself([0.0, 20.0]), "the tongue is in the web, {inside_out:04b}");
            assert!(part.meets_itself([20.0, 0.0]), "along X each layer meets itself, {inside_out:04b}");
        }
    }

    #[test]
    fn a_stock_that_is_not_known_proves_nothing() {
        let dex = Dexel::block(0.0, 0.0, 40.0, 40.0, 20.0, 0.5).expect("a grid");
        assert!(!Solid::of(&Body::on_floor(dex, 0.0), &[]).meets_itself([5.0, 0.0]));
    }
}
