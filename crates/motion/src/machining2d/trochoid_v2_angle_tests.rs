//! A second reader of the contact angle for the laws of the V2 Trochoidal
//! Slot (#8837): it shares no code with `v2_contact`. #9506: the cuts lie in
//! a grid, so that a point asks only the cuts that can reach it.
//! Provenance: our own (from the review of #8936 by gh-6771450); the area
//! that a disc sweeps is the set of the points nearer than its radius.

use super::*;

/// The radius of the tool, and how near to a chord of a cut a point is cleared.
const R: f64 = 3.0;
const CLEARS: f64 = R + 0.0015;
/// The size (mm) of a cell of the grid.
const CELL: f64 = 0.25;

/// The chords of the cuts so far. A cell that one chord clears whole holds
/// `None`; each other cell holds the chords that clear a part of it.
struct Cuts {
    lo: Point2,
    nx: usize,
    cells: Vec<Option<Vec<(Point2, Point2)>>>,
}

impl Cuts {
    /// The grid over the slot of the width `w` from [`A`] to [`B`].
    fn new(w: f64) -> Self {
        let lo = Point2::new(A.x.min(B.x) - 0.5 * w - CELL, A.y.min(B.y) - 0.5 * w - CELL);
        let count = |a: f64, b: f64| (((a - b).abs() + w) / CELL).ceil() as usize + 3;
        let (nx, ny) = (count(A.x, B.x), count(A.y, B.y));
        Self { lo, nx, cells: vec![Some(Vec::new()); nx * ny] }
    }

    fn push(&mut self, a: Point2, b: Point2) {
        let half = CELL * std::f64::consts::FRAC_1_SQRT_2;
        for (i, cell) in self.cells.iter_mut().enumerate() {
            let Some(near) = cell else { continue };
            let mid = Point2::new(self.lo.x + ((i % self.nx) as f64 + 0.5) * CELL, self.lo.y + ((i / self.nx) as f64 + 0.5) * CELL);
            let d = check::seg_dist(mid, a, b);
            if d + half < R {
                *cell = None;
            } else if d - half <= CLEARS + 1e-6 {
                near.push((a, b));
            }
        }
    }

    /// No cut clears `q`, a point of the slot.
    fn stands(&self, q: Point2) -> bool {
        let (ix, iy) = (((q.x - self.lo.x) / CELL) as usize, ((q.y - self.lo.y) / CELL) as usize);
        self.cells[iy * self.nx + ix].as_ref().is_some_and(|near| near.iter().rev().all(|s| check::seg_dist(q, s.0, s.1) > CLEARS))
    }
}

/// The largest contact angle (deg) of the flat cuts after the helix, the arcs
/// too, for a tool of 6 mm in the slot of the width `w` from [`A`] to [`B`].
/// The cut area is the set of the points nearer than the radius to a chord of
/// an earlier feed. It reads each 0.1 mm, each chord (about a degree) of an arc
/// tighter than the tool, and the end of each move, 360 rays a half rim.
pub(super) fn true_angle(path: &Toolpath, w: f64) -> f64 {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut cut = Cuts::new(w);
    let (mut worst, mut after_helix, mut since) = (0.0_f64, false, 0.0_f64);
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let low = m.from.z.min(m.to.z);
        let flat = m.from.z == m.to.z;
        after_helix |= flat && m.arc.is_none();
        let tight = m.arc.is_some_and(|a| (m.from.x - a.center.x).hypot(m.from.y - a.center.y) < R);
        let chords = m.segments3(if tight { 0.00002 } else { 0.0002 });
        for (i, (a, b)) in chords.iter().enumerate().filter(|(_, (a, b))| a.z.max(b.z) <= low + 1e-6) {
            let last = i + 1 == chords.len();
            let (a, b) = (Point2::new(a.x, a.y), Point2::new(b.x, b.y));
            let (len, ahead) = ((b.x - a.x).hypot(b.y - a.y), (b.y - a.y).atan2(b.x - a.x));
            since += len;
            let n = if flat && after_helix && (last || tight || since >= 0.1) { (len / 0.1).ceil().max(1.0) as usize } else { 0 };
            since = if n > 0 { 0.0 } else { since };
            for i in 1..=n {
                let t = i as f64 / n as f64;
                let c = Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
                let (mut run, mut most) = (0, 0);
                for k in 0..360 {
                    let q = ahead - FRAC_PI_2 + PI * (f64::from(k) + 0.5) / 360.0;
                    let q = Point2::new(c.x + (R + 0.003) * q.cos(), c.y + (R + 0.003) * q.sin());
                    let stands = check::seg_dist(q, A, B) <= 0.5 * w && check::seg_dist(q, a, c) > CLEARS && cut.stands(q);
                    run = if stands { run + 1 } else { 0 };
                    most = most.max(run);
                }
                worst = worst.max(0.5 * f64::from(most));
            }
            cut.push(a, b);
        }
    }
    worst
}
