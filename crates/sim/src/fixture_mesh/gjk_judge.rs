//! The judge of the random comparison of the separation search (#9941). It
//! shares no code with the search: no support point, no simplex, no vector
//! helper. It brackets the true distance of a swept tool and a target:
//!
//! - [`Judge::apart`] is a distance that a plane proves. The least value of
//!   the tool along a direction has a closed form: the lower end of the run,
//!   the lower end of the axis, less the radius times the sine to the axis.
//! - [`Judge::near`] is the distance of a real point of the target to the
//!   tool, and how deep that point is in the tool.
//!
//! Each is found by a random climb, so each is a true bound, also where the
//! climb stops early. A test can call an answer wrong only by a bound.
//!
//! Provenance: the projection of a cylinder on a line is elementary geometry;
//! the climb is a (1+1) evolution strategy with a step rule. Our own code.

pub(super) type P = [f64; 3];

/// Numbers of a fixed seed (xorshift64*).
pub(super) struct Rng(pub u64);

impl Rng {
    pub(super) fn unit(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub(super) fn within(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    pub(super) fn point(&mut self, half: f64) -> P {
        [0; 3].map(|_| self.within(-half, half))
    }

    pub(super) fn direction(&mut self) -> P {
        loop {
            let p = self.point(1.0);
            let l = length(p);
            if l > 0.05 && l <= 1.0 {
                return p.map(|c| c / l);
            }
        }
    }
}

pub(super) fn inner(a: P, b: P) -> f64 {
    a[0].mul_add(b[0], a[1].mul_add(b[1], a[2] * b[2]))
}

pub(super) fn length(a: P) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

/// `p + s d`.
pub(super) fn along(p: P, d: P, s: f64) -> P {
    [0, 1, 2].map(|k| s.mul_add(d[k], p[k]))
}

pub(super) fn normal(a: P, b: P) -> P {
    [a[1].mul_add(b[2], -(a[2] * b[1])), a[2].mul_add(b[0], -(a[0] * b[2])), a[0].mul_add(b[1], -(a[1] * b[0]))]
}

/// The tool and the corners of the target, as the judge reads them.
pub(super) struct Judge<'a> {
    pub p0: P,
    pub p1: P,
    pub a: P,
    pub lo: f64,
    pub hi: f64,
    pub r: f64,
    pub corners: &'a [P],
}

impl Judge<'_> {
    /// The gap that the plane square to `u` proves; negative for an overlap.
    pub(super) fn gap_along(&self, u: P) -> f64 {
        let l = length(u);
        if !(l > 0.0 && l.is_finite()) {
            return f64::NEG_INFINITY;
        }
        let u = u.map(|c| c / l);
        let up = inner(u, self.a);
        let tool = inner(u, self.p0).min(inner(u, self.p1)) + (up * self.lo).min(up * self.hi) - self.r * length(normal(u, self.a));
        let target = self.corners.iter().map(|q| inner(u, *q)).fold(f64::NEG_INFINITY, f64::max);
        tool - target
    }

    /// The largest gap found that a plane proves.
    pub(super) fn apart(&self, rng: &mut Rng, rounds: usize) -> f64 {
        let n = self.corners.len() as f64;
        let mid = self.corners.iter().fold([0.0; 3], |m, q| along(m, *q, 1.0 / n));
        let body = along([0, 1, 2].map(|k| 0.5 * (self.p0[k] + self.p1[k])), self.a, 0.5 * (self.lo + self.hi));
        let run = along(self.p1, self.p0, -1.0);
        let sides: Vec<P> = self.corners.windows(2).map(|w| along(w[1], w[0], -1.0)).collect();
        let mut from = vec![self.a, along(body, mid, -1.0), normal(run, self.a), [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for (i, s) in sides.iter().enumerate() {
            from.push(normal(*s, self.a));
            from.extend(sides.iter().skip(i + 1).map(|t| normal(*s, *t)));
        }
        for q in self.corners {
            let up = inner(along(*q, self.p0, -1.0), self.a).clamp(self.lo, self.hi);
            from.push(along(along(self.p0, self.a, up), *q, -1.0));
        }
        let (mut best, mut at) = (f64::NEG_INFINITY, self.a);
        for u in from.into_iter().flat_map(|u| [u, u.map(|c| -c)]) {
            let g = self.gap_along(u);
            if g > best {
                let l = length(u);
                (best, at) = (g, u.map(|c| c / l));
            }
        }
        let mut step = 0.3;
        for _ in 0..rounds {
            if step < 1e-11 {
                break;
            }
            let u = along(at, rng.direction(), step);
            let g = self.gap_along(u);
            if g > best {
                let l = length(u);
                (best, at) = (g, u.map(|c| c / l));
                step *= 1.6;
            } else {
                step *= 0.88;
            }
        }
        best
    }

    /// The distance of the point `q` to the tool, less its depth in it.
    fn off(&self, q: P) -> f64 {
        let run = along(self.p1, self.p0, -1.0);
        let at = |t: f64| {
            let d = along(along(q, self.p0, -1.0), run, -t);
            let up = inner(d, self.a);
            let (side, end) = (length(along(d, self.a, -up)) - self.r, (self.lo - up).max(up - self.hi));
            if side > 0.0 && end > 0.0 { side.hypot(end) } else { side.max(end) }
        };
        let (mut s, mut e) = (0.0, 1.0);
        for _ in 0..if length(run) > 0.0 { 40 } else { 0 } {
            let (x, y) = (s + (e - s) / 3.0, e - (e - s) / 3.0);
            if at(x) <= at(y) { e = y } else { s = x }
        }
        at(0.0).min(at(1.0)).min(at(0.5 * (s + e)))
    }

    /// The least distance found of a point of the target; negative: that
    /// point is so deep in the tool.
    pub(super) fn near(&self, rng: &mut Rng, rounds: usize) -> f64 {
        let n = self.corners.len();
        let place = |w: &[f64]| {
            let sum: f64 = w.iter().sum();
            self.corners.iter().zip(w).fold([0.0; 3], |p, (q, w)| along(p, *q, w / sum))
        };
        let (mut at, mut best) = (vec![1.0; n], self.off(place(&vec![1.0; n])));
        for i in 0..n {
            let one: Vec<f64> = (0..n).map(|k| if k == i { 1.0 } else { 0.0 }).collect();
            let d = self.off(place(&one));
            if d < best {
                (best, at) = (d, one);
            }
        }
        let mut step = 0.5;
        for _ in 0..rounds {
            if step < 1e-11 {
                break;
            }
            let w: Vec<f64> = at.iter().map(|w| (w + step * rng.within(-1.0, 1.0)).max(0.0)).collect();
            let sum: f64 = w.iter().sum();
            if sum <= 1e-9 {
                continue;
            }
            let d = self.off(place(&w));
            if d < best {
                (best, at) = (d, w.iter().map(|w| w / sum).collect());
                step *= 1.5;
            } else {
                step *= 0.9;
            }
        }
        best
    }
}
