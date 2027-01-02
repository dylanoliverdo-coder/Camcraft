//! How far the tall columns of a field are, so that the read of the spindle nose ([`super::nose_cut`], #10179) does not go through the
//! columns for a run that is near none of them. It leaves no place out: a run that is not surely far from each one is read.
//!
//! Provenance: our own code, from the plain geometry of parabolas: the least squared distance along a line is their lower envelope.

use crate::geometry::Point3;
use crate::stock_sim::Dexel;

/// The most steps along one run.
const MOST_STEPS: usize = 64;

pub(super) struct Far {
    /// From the centre of each column to the nearest centre of a tall one, in cells, squared.
    near2: Vec<f64>,
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
}

impl Far {
    /// The columns of `d` that are higher than `level` are tall, and so is one with no number.
    pub(super) fn of(d: &Dexel, level: f64) -> Self {
        let low = |k: usize| d.top_at(k) <= level;
        let first = d.center(0, 0);
        Self::from(|k| !low(k), [first.x, first.y, d.cell], [d.nx, d.ny])
    }

    fn from(tall: impl Fn(usize) -> bool, [x0, y0, cell]: [f64; 3], [nx, ny]: [usize; 2]) -> Self {
        let mut near2: Vec<f64> = (0..nx * ny).map(|k| if tall(k) { 0.0 } else { f64::INFINITY }).collect();
        let mut line = Vec::new();
        for row in near2.chunks_mut(nx.max(1)) {
            line.clear();
            line.extend_from_slice(row);
            for (to, v) in row.iter_mut().zip(nearest(&line)) {
                *to = v;
            }
        }
        for ix in 0..nx {
            line.clear();
            line.extend(near2.iter().skip(ix).step_by(nx));
            for (to, v) in near2.iter_mut().skip(ix).step_by(nx).zip(nearest(&line)) {
                *to = v;
            }
        }
        Self { near2, x0, y0, cell, nx, ny }
    }

    /// Is no centre of a tall column within `r` of the run `a` to `b`? `false` where it is not sure.
    pub(super) fn is_clear(&self, a: Point3, b: Point3, r: f64) -> bool {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        let mut s = 0.0;
        for _ in 0..MOST_STEPS {
            let t = if len > 0.0 { (s / len).min(1.0) } else { 0.0 };
            // Each point that is nearer than the distance has the same answer.
            let room = self.at_least(a.x + dx * t, a.y + dy * t) - r;
            if room.is_nan() || room <= 0.25 * self.cell {
                return false;
            }
            if s + room >= len {
                return true;
            }
            s += room;
        }
        false
    }

    /// No tall centre is nearer to the place than this. A place past the field is no nearer than the place on its edge.
    fn at_least(&self, x: f64, y: f64) -> f64 {
        let on = |v: f64, from: f64, n: usize| ((v - from) / self.cell).clamp(0.0, n.saturating_sub(1) as f64);
        let (u, v) = (on(x, self.x0, self.nx), on(y, self.y0, self.ny));
        let (i, j) = (u.round(), v.round());
        // The two are in the field after the clamp; a place with no number is at none.
        let near = self.near2.get(i as usize + j as usize * self.nx).map_or(0.0, |d| d.sqrt());
        if u.is_nan() || v.is_nan() { f64::NAN } else { (near - (u - i).hypot(v - j)) * self.cell }
    }
}

/// For each place of `f` the least of `f[q] + (p - q)^2`.
fn nearest(f: &[f64]) -> Vec<f64> {
    // The parabolas of the lower envelope: the place of each, and from where on it is the lowest.
    let mut low: Vec<(usize, f64)> = Vec::new();
    for (q, v) in f.iter().enumerate().filter(|(_, v)| v.is_finite()) {
        let meets = |p: usize| ((v + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2 * (q - p)) as f64;
        while low.last().is_some_and(|(p, from)| meets(*p) <= *from) {
            low.pop();
        }
        let from = low.last().map_or(f64::NEG_INFINITY, |(p, _)| meets(*p));
        low.push((q, from));
    }
    let mut k = 0;
    (0..f.len())
        .map(|p| {
            while low.get(k + 1).is_some_and(|(_, from)| *from < p as f64) {
                k += 1;
            }
            low.get(k).map_or(f64::INFINITY, |(q, _)| f[*q] + p.abs_diff(*q).pow(2) as f64)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;

    /// The distance is the one of a search over all places, and a run is clear only if no tall centre is in its reach.
    #[test]
    fn a_far_run_has_no_tall_column_in_reach() {
        let mut seed = 7_u64;
        let mut next = move |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % n
        };
        let (mut clear, mut not) = (0, 0);
        for _ in 0..60 {
            let (nx, ny) = (30, 20);
            let tall: Vec<usize> = (0..next(5)).map(|_| next(600) as usize).collect();
            let far = Far::from(|k| tall.contains(&k), [0.5, 0.5, 1.0], [nx, ny]);
            let place = |k: usize| Point2::new((k % nx) as f64 + 0.5, (k / nx) as f64 + 0.5);
            for k in 0..nx * ny {
                let c = place(k);
                let least = tall.iter().map(|t| (place(*t).x - c.x).hypot(place(*t).y - c.y)).fold(f64::INFINITY, f64::min);
                assert!((far.at_least(c.x, c.y) - least).abs() < 1e-9 || least.is_infinite(), "{k}: {least}");
            }
            for _ in 0..50 {
                let mut at = |w: u64| next(w * 10) as f64 * 0.1 - 10.0;
                let (a, b) = (Point3::new(at(50), at(40), 0.0), Point3::new(at(50), at(40), 0.0));
                let r = 6.0;
                let met = (0..=2000).any(|i| {
                    let t = f64::from(i) / 2000.0;
                    let (x, y) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    tall.iter().any(|k| (place(*k).x - x).hypot(place(*k).y - y) <= r)
                });
                let says = far.is_clear(a, b, r);
                assert!(!(says && met), "{a:?} {b:?} {tall:?}");
                if says { clear += 1 } else { not += usize::from(!met) }
            }
        }
        assert!(clear > 500 && not * 5 < clear, "{clear} are said clear, and {not} clear ones are not");
        let (o, lost) = (Point3::new(0.0, 0.0, 0.0), Point3::new(f64::NAN, 0.0, 0.0));
        assert!(!Far::from(|_| false, [0.5, 0.5, 1.0], [3, 2]).is_clear(lost, o, 1.0) && Far::from(|_| false, [0.5, 0.5, 1.0], [3, 2]).is_clear(o, o, 1.0));
    }
}
