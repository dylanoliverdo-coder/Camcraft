//! Which stretches of a ray out of the work's axis stand in the finished
//! part (#7667): the flute pass ([`super::rotary_flute`]) judges a cut
//! against these, not against the outermost radius `P` alone. Beside the
//! wall of a keyway a ray leaves the part at the slot's floor, crosses
//! the open slot and enters the part again: `P` is on the far side, and
//! the slot between is air.
//!
//! - **By parity.** A ray crosses the skin of a closed mesh once for each
//!   change between part and air, and past the last crossing is air. So
//!   the crossings pair up from the outside in, whatever way the facets
//!   are wound, and an odd one out is the part standing round the axis.
//!   Where closed bodies overlap, the shared part reads as air: less is
//!   judged there, never more.
//! - **A ray on an edge** counts a crossing twice or not at all. It is
//!   cast again from an origin moved by some nanometres.
//! - **Crossings that do not pair up.** All rays of one station leave the
//!   axis at one point, so on a closed mesh they all cross an odd number
//!   of times, or all an even one. A station where they do not is an open
//!   mesh there: which side is part is not known, and nothing is judged
//!   by the flute read at that station - as before #7575.
//!
//! Provenance: point-in-solid by ray parity is textbook (Haines, "Point
//! in Polygon Strategies", Graphics Gems IV, 1994, in 3-D). Our own code.

use crate::geometry::{Point3, Triangle};
use crate::stock_sim::{dist_pt_tri, dist_seg_tri};

use super::rotary_geom::{add_s, ray_hit, V3};

/// Nothing to judge on the ray: it meets no part, or nobody can say where.
const NONE: u32 = 0;
/// Part from the axis out to `P`, all of it.
const TO_P: u32 = 1;
/// A crossing this near a facet's rim (barycentric) may be the crossing of
/// its neighbour too; one this near the axis, mm, may be on either side.
const RIM: f64 = 1e-9;
/// How far the origin of a ray on an edge is moved, mm, one try after the
/// other: past any rounding, far below what the law resolves.
const NUDGE: [f64; 3] = [1e-6, 7e-6, 4e-5];

/// The part's stretches on every ray of the field.
#[derive(Default)]
pub(super) struct Solids<'a> {
    tris: &'a [Triangle],
    /// The facets that reach into each station.
    rows: Vec<Vec<usize>>,
    /// One word for each cell: [`NONE`], [`TO_P`], or 2 + its place in `more`.
    cell: Vec<u32>,
    /// The first and one past the last stretch of a cell in `runs`.
    more: Vec<(u32, u32)>,
    runs: Vec<(f64, f64)>,
}

impl<'a> Solids<'a> {
    /// The stretches of the cell `k`, whose outermost radius is `p`.
    pub(super) fn on(&self, k: usize, p: f64) -> impl Iterator<Item = (f64, f64)> + '_ {
        let word = self.cell.get(k).copied().unwrap_or(NONE);
        let many = word.checked_sub(2).and_then(|i| self.more.get(i as usize)).map_or(&[][..], |&(a, b)| &self.runs[a as usize..b as usize]);
        (word == TO_P).then_some((f64::NEG_INFINITY, p)).into_iter().chain(many.iter().copied())
    }

    /// Whether a point of the ray `o + t d` from `lo` to `hi`, a stretch in
    /// the part, stands more than `by` from the part's skin. `rows` are the
    /// stations within `by` of it. No point nearer than `by - skin` to one
    /// that stands `skin` deep can be `by` deep, so the walk leaves those out.
    pub(super) fn deeper(&self, by: f64, (o, d): (V3, V3), (lo, hi): (f64, f64), rows: std::ops::RangeInclusive<usize>) -> bool {
        if lo > hi {
            return false;
        }
        let at = |t: f64| {
            let q = add_s(o, d, t);
            Point3::new(q[0], q[1], q[2])
        };
        let near: Vec<&Triangle> = self.rows[rows].iter().flatten().map(|&k| &self.tris[k]).filter(|t| dist_seg_tri(at(lo), at(hi), t) <= by).collect();
        let mut t = lo;
        while t <= hi {
            let skin = near.iter().map(|f| dist_pt_tri(at(t), f)).fold(f64::INFINITY, f64::min);
            if skin > by {
                return true;
            }
            t += (by - skin).max(0.05 * by);
        }
        false
    }

    /// Take the next station's rays in: the crossings of each in order, or
    /// `None` for a ray that stays on an edge.
    fn push_row(&mut self, rays: &[Option<Vec<f64>>]) {
        let odd = |r: &Vec<f64>| r.len() % 2 == 1;
        let closed = rays.iter().flatten().all(odd) || !rays.iter().flatten().any(odd);
        for ray in rays {
            let word = match ray.as_deref().filter(|_| closed) {
                None | Some([]) => NONE,
                Some([_]) => TO_P,
                Some(r) => {
                    let first = self.runs.len() as u32;
                    if let (1, Some(&end)) = (r.len() % 2, r.first()) {
                        self.runs.push((f64::NEG_INFINITY, end));
                    }
                    self.runs.extend(r[r.len() % 2..].as_chunks::<2>().0.iter().map(|c| (c[0], c[1])));
                    self.more.push((first, self.runs.len() as u32));
                    self.more.len() as u32 + 1
                }
            };
            self.cell.push(word);
        }
    }
}

/// The part cast on every ray: the outermost radius it meets (0 where it
/// meets nothing) and the stretches behind it. `rows` are the facets by
/// station, `ray` the rays of a station, `off` a direction that lies along
/// none of them.
pub(super) fn cast(tris: &[Triangle], rows: Vec<Vec<usize>>, nth: usize, ray: impl Fn(usize, usize) -> (V3, V3), off: V3) -> (Vec<f64>, Solids<'_>) {
    let (mut p, mut solid) = (Vec::with_capacity(rows.len() * nth), Solids { tris, ..Solids::default() });
    for (iv, row) in rows.iter().enumerate() {
        let mut rays = Vec::with_capacity(nth);
        for j in 0..nth {
            let (o, d) = ray(iv, j);
            let mut out = Vec::new();
            let clean = crossings(o, d, tris, row, &mut out);
            p.push(out.iter().copied().fold(0.0, f64::max));
            let clean = clean || NUDGE.iter().any(|&n| crossings(add_s(o, off, n), d, tris, row, &mut out));
            out.sort_by(f64::total_cmp);
            rays.push(clean.then_some(out));
        }
        solid.push_row(&rays);
    }
    solid.rows = rows;
    (p, solid)
}

/// The crossings of the ray `o + t d` with the facets `row` of `tris` into
/// `out`; false when one is on a rim, or on the axis.
fn crossings(o: V3, d: V3, tris: &[Triangle], row: &[usize], out: &mut Vec<f64>) -> bool {
    out.clear();
    let mut clean = true;
    for &k in row {
        if let Some((t, rim)) = ray_hit(o, d, &tris[k]) {
            clean &= rim > RIM && t.abs() > RIM;
            if t > 1e-12 {
                out.push(t);
            }
        }
    }
    clean
}

#[cfg(test)]
#[path = "rotary_solid_tests.rs"]
mod tests;
