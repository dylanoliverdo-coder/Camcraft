//! The box that holds a body's material (#7396): a column is read at its
//! centre, so a side face standing between the last centre with material
//! and the first empty one can be anywhere between those two centres -
//! up to half a cell past the cell edge [`Body::bounds`] reports. The
//! holding box widens each side face to where the face can be: found by
//! exact reads where the body keeps its continuous history, else the
//! empty column's centre. Never inside the material.
//!
//! Provenance: plain bisection over the body's own exact ray reads.

use super::carry::Body;
use crate::geometry::Point3;

/// How close the bisection brings a face found between two centres.
const FACE_EPS: f64 = 1e-6;

impl Body {
    /// The box that holds every bit of material standing in the body:
    /// [`Body::bounds`], with each side face widened past any material
    /// between a column's centre and its empty neighbour's (the top and
    /// floor heights are read per column, as in `bounds`). Assumes the
    /// material on a line runs unbroken from its outermost column out to
    /// the face. `None` if there is no material.
    #[must_use]
    pub fn holding_bounds(&self) -> Option<(Point3, Point3)> {
        let (mut lo, mut hi) = self.bounds()?;
        for along_x in [true, false] {
            for outward in [-1.0, 1.0] {
                let mut bound = match (along_x, outward < 0.0) {
                    (true, true) => lo.x,
                    (true, false) => hi.x,
                    (false, true) => lo.y,
                    (false, false) => hi.y,
                };
                let lines = if along_x { self.dex.ny } else { self.dex.nx };
                for line in 0..lines {
                    if let Some(face) = self.face_past(along_x, outward, line, bound) {
                        bound = face;
                    }
                }
                match (along_x, outward < 0.0) {
                    (true, true) => lo.x = bound,
                    (true, false) => hi.x = bound,
                    (false, true) => lo.y = bound,
                    (false, false) => hi.y = bound,
                }
            }
        }
        Some((lo, hi))
    }

    /// Where the material on lattice line `line` (a row for `along_x`,
    /// else a column) can reach past `bound` on its `outward` side, if it
    /// can: between its outermost centre with material and the empty
    /// centre beyond it. `None` at the lattice's own edge (the blank's
    /// face) and where the line cannot pass `bound`.
    fn face_past(&self, along_x: bool, outward: f64, line: usize, bound: f64) -> Option<f64> {
        let d = &self.dex;
        let steps = if along_x { d.nx } else { d.ny };
        let cell = |s: usize| if along_x { (s, line) } else { (line, s) };
        let filled = |s: usize| {
            let (ix, iy) = cell(s);
            !self.empty_at(ix + iy * d.nx)
        };
        let outer = if outward < 0.0 { (0..steps).find(|&s| filled(s))? } else { (0..steps).rev().find(|&s| filled(s))? };
        let beyond = if outward < 0.0 { outer.checked_sub(1)? } else { Some(outer + 1).filter(|&s| s < steps)? };
        let (bx, by) = cell(beyond);
        let c = d.center(bx, by);
        let (empty, fixed) = if along_x { (c.x, c.y) } else { (c.y, c.x) };
        if (empty - bound) * outward <= 0.0 {
            return None; // the empty centre is not past the bound
        }
        let at = |t: f64| if along_x { (t, fixed) } else { (fixed, t) };
        let has = |t: f64| {
            let (x, y) = at(t);
            self.continuous_spans_at(x, y).map_or(true, |s| !s.is_empty())
        };
        if self.dex.history.is_none() {
            return Some(empty);
        }
        if !has(bound) {
            return None; // the line's material ends inside the bound
        }
        if has(empty) {
            return Some(empty); // the centre reads otherwise: keep the safe end
        }
        let (mut out, mut inside) = (empty, bound);
        while (out - inside).abs() > FACE_EPS {
            let mid = 0.5 * (out + inside);
            if has(mid) { inside = mid } else { out = mid }
        }
        Some(out)
    }
}
