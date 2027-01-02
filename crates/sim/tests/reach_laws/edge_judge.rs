//! #9658: the judge and the jobs of [`super::edge_field`]. The judge is plane geometry and uses no code
//! of the laws: at each point of a grid the metal is the true top of the raw stock, less the lowest place
//! that each earlier feed came to there. The tool of the rapid is one tolerance narrower, as the law reads it.
//!
//! Provenance: our own fixtures, from the sweep in the review of #9739; no vendor material.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_capsule, cut_read, island_threshold, raw_top).

use super::sideways_rapids::at;
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cylinder};

pub(super) type P3 = (f64, f64, f64);
pub(super) const TOL: f64 = 0.01;
/// Half the side of the stock, and its top.
pub(super) const HALF: f64 = 12.0;
pub(super) const TOP: f64 = 10.0;

/// SplitMix64.
pub(super) struct Rng(pub(super) u64);
impl Rng {
    pub(super) fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
    pub(super) fn within(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    pub(super) fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[((self.unit() * of.len() as f64) as usize).min(of.len() - 1)]
    }
}

/// An end with a corner arc of radius `c` at its rim: 0 is a flat end, `r` a ball.
#[derive(Clone, Copy, Debug)]
pub(super) struct End {
    pub(super) r: f64,
    pub(super) c: f64,
}
impl End {
    fn rise(&self, rho: f64) -> f64 {
        let out = rho - (self.r - self.c);
        if out <= 0.0 || self.c <= 0.0 { 0.0 } else { self.c - (self.c * self.c - out * out).max(0.0).sqrt() }
    }
}

/// The lowest place of the end over `q` on the way from `a` to `b`, with a body `r` wide.
fn lowest(e: &End, r: f64, a: P3, b: P3, q: (f64, f64)) -> f64 {
    let (dx, dy, dz) = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    let far = |t: f64| (a.0 + dx * t - q.0).hypot(a.1 + dy * t - q.1);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-14 {
        let d = far(0.0);
        return if d > r { f64::INFINITY } else { a.2.min(b.2) + e.rise(d) };
    }
    let mid = ((q.0 - a.0) * dx + (q.1 - a.1) * dy) / len2;
    let off = far(mid);
    if off > r {
        return f64::INFINITY;
    }
    let half = ((r * r - off * off).max(0.0) / len2).sqrt();
    let (mut lo, mut hi) = ((mid - half).max(0.0), (mid + half).min(1.0));
    if lo > hi {
        return f64::INFINITY;
    }
    let z = |t: f64| a.2 + dz * t + e.rise(far(t).min(r));
    if dz == 0.0 {
        return z(mid.clamp(0.0, 1.0));
    }
    // The rise is convex, so the height along the way is too.
    for _ in 0..40 {
        let (u, v) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if z(u) <= z(v) { hi = v } else { lo = u }
    }
    z(lo).min(z(hi))
}

/// How deep the rapid `a -> b` goes into what `cuts` left of the job's stock. Below 0 it is the least air
/// under the tool, and minus infinity where no metal is under it. `cell` is the side of a cell.
pub(super) fn depth(e: &End, cuts: &[(P3, P3)], (a, b): (P3, P3), job: &Job, cell: f64) -> f64 {
    let (r, lim) = (e.r - TOL, job.lim);
    let (x0, x1) = ((a.0.min(b.0) - r).max(lim[0]), (a.0.max(b.0) + r).min(lim[1]));
    let (y0, y1) = ((a.1.min(b.1) - r).max(lim[2]), (a.1.max(b.1) + r).min(lim[3]));
    let reaches = |(p, q): &(P3, P3)| p.0.max(q.0) + e.r >= x0 && p.0.min(q.0) - e.r <= x1 && p.1.max(q.1) + e.r >= y0 && p.1.min(q.1) - e.r <= y1;
    let near: Vec<(P3, P3)> = cuts.iter().copied().filter(reaches).collect();
    let n = |lo: f64, hi: f64| if hi > lo { ((hi - lo) / cell).ceil() as usize } else { 0 };
    let (nx, ny) = (n(x0, x1), n(y0, y1));
    let mut best = f64::NEG_INFINITY;
    for ix in 0..nx {
        for iy in 0..ny {
            let q = (x0 + (x1 - x0) * (ix as f64 + 0.5) / nx as f64, y0 + (y1 - y0) * (iy as f64 + 0.5) / ny as f64);
            let tool = lowest(e, r, a, b, q);
            let Some(mut left) = job.top(q.0, q.1).filter(|_| tool.is_finite()) else { continue };
            for &(p, s) in &near {
                if left - tool <= best {
                    break; // this point can no longer be the deepest
                }
                left = left.min(lowest(e, e.r, p, s, q));
            }
            best = best.max(left - tool);
        }
    }
    best
}

/// A flat quad, counter-clockwise from outside, with one of its two diagonals.
fn quad(out: &mut Vec<Triangle>, one: bool, q: [P3; 4]) {
    let [a, b, c, d] = q.map(|q| Point3::new(q.0, q.1, q.2));
    out.extend(if one { [Triangle::new(a, b, c), Triangle::new(a, c, d)] } else { [Triangle::new(a, b, d), Triangle::new(b, c, d)] });
}

/// A closed body under the line `line` (X, Z), from `y0` to `y1`, with its floor at `z0`.
struct Body {
    line: Vec<(f64, f64)>,
    y0: f64,
    y1: f64,
    z0: f64,
}
impl Body {
    fn top(&self, x: f64) -> Option<f64> {
        self.line.windows(2).find(|w| x >= w[0].0 && x <= w[1].0).map(|w| w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0))
    }
    fn facets(&self, g: &mut Rng, floor: bool) -> Vec<Triangle> {
        let (mut f, z0, y0, y1) = (Vec::new(), self.z0, self.y0, self.y1);
        for w in self.line.windows(2) {
            let ((a, za), (b, zb)) = (w[0], w[1]);
            quad(&mut f, g.unit() < 0.5, [(a, y0, za), (b, y0, zb), (b, y1, zb), (a, y1, za)]);
            if floor {
                quad(&mut f, g.unit() < 0.5, [(a, y1, z0), (b, y1, z0), (b, y0, z0), (a, y0, z0)]);
            }
            quad(&mut f, g.unit() < 0.5, [(a, y0, z0), (b, y0, z0), (b, y0, zb), (a, y0, za)]);
            quad(&mut f, g.unit() < 0.5, [(b, y1, z0), (a, y1, z0), (a, y1, za), (b, y1, zb)]);
        }
        let ((a, za), (b, zb)) = (self.line[0], self.line[self.line.len() - 1]);
        quad(&mut f, g.unit() < 0.5, [(a, y1, z0), (a, y0, z0), (a, y0, za), (a, y1, za)]);
        quad(&mut f, g.unit() < 0.5, [(b, y0, z0), (b, y1, z0), (b, y1, zb), (b, y0, zb)]);
        f
    }
}

/// The top of a part: a ramp, a roof, a flat face, a valley, a step, a plateau or a dome.
fn line(g: &mut Rng, x0: f64, x1: f64) -> Vec<(f64, f64)> {
    let (lo, hi) = (g.within(2.0, 4.5), g.within(5.0, 8.5));
    let w = x1 - x0;
    let c = x0 + w * g.pick(&[0.5, 0.433, 0.3]);
    match (g.unit() * 7.0) as usize {
        0 => vec![(x0, lo), (x1, hi)],
        1 => vec![(x0, lo), (c, hi), (x1, lo)],
        2 => vec![(x0, hi), (x1, hi)],
        3 => vec![(x0, hi), (c, lo), (x1, hi)],
        4 => vec![(x0, lo), (c, lo), (c + 0.4, hi), (x1, hi)],
        5 => vec![(x0, lo), (x0 + 0.3 * w, hi), (x0 + 0.7 * w, hi), (x1, lo)],
        _ => {
            let arch = |t: f64| (x0 + w * t, lo + (hi - lo) * (std::f64::consts::PI * t).sin());
            (0..=16).map(|k| arch(f64::from(k) / 16.0)).collect()
        }
    }
}

/// The tip height at `x` with which `e` just touches the bodies (all long in Y).
fn seat(bodies: &[Body], e: &End, x: f64) -> f64 {
    let top = |u: f64| bodies.iter().filter_map(|b| b.top(u)).reduce(f64::max);
    let fan = (0..=240).map(|k| x - e.r + 2.0 * e.r * f64::from(k) / 240.0);
    let corners = bodies.iter().flat_map(|b| b.line.iter().map(|p| p.0));
    let seen = fan.chain(corners).filter(|u| (u - x).abs() <= e.r);
    seen.filter_map(|u| top(u).map(|z| z - e.rise((u - x).abs()))).fold(0.5, f64::max)
}

/// The passes of a finish over the bodies, along Y or along X.
fn finish(g: &mut Rng, bodies: &[Body], e: &End, moves: &mut Vec<Move>) {
    let step = g.pick(&[0.5, 1.0, 1.5]);
    let miss = g.pick(&[0.0, 0.004]); // a pass is under the seat by up to its tolerance
    if g.unit() < 0.5 {
        let mut x = -HALF;
        while x <= HALF + 1e-9 {
            let z = seat(bodies, e, x) - miss;
            moves.push(at(MoveKind::Feed, (x, -HALF, z), (x, HALF, z)));
            x += step;
        }
    } else {
        let place = |k: i32| {
            let x = -HALF + 2.0 * HALF * f64::from(k) / 60.0;
            (x, seat(bodies, e, x) - miss)
        };
        let line: Vec<(f64, f64)> = (0..=60).map(place).collect();
        let mut y = -HALF;
        while y <= HALF + 1e-9 {
            moves.extend(line.windows(2).map(|w| at(MoveKind::Feed, (w[0].0, y, w[0].1), (w[1].0, y, w[1].1))));
            y += step;
        }
    }
}

/// Up to five feeds anywhere, some of them over a level that was cut first.
fn feeds(g: &mut Rng, floor: f64, e: &End, moves: &mut Vec<Move>) {
    if g.unit() < 0.4 {
        let z = g.within(floor.max(6.0), 9.8);
        let mut y = -15.0;
        while y <= 15.0 {
            moves.push(at(MoveKind::Feed, (-20.0, y, z), (20.0, y, z)));
            y += 1.2 * e.r;
        }
    }
    for _ in 0..1 + (g.unit() * 5.0) as usize {
        let a = (g.within(-15.0, 15.0), g.within(-15.0, 15.0), if g.unit() < 0.3 { floor } else { g.within(floor, 9.9) });
        let b = (g.within(-15.0, 15.0), g.within(-15.0, 15.0), if g.unit() < 0.6 { a.2 } else { g.within(floor, 9.9) });
        moves.push(at(MoveKind::Feed, a, b));
    }
}

/// The stock, the part and the cuts of one job, before its rapid.
pub(super) struct Job {
    set: &'static str,
    pub(super) moves: Vec<Move>,
    pub(super) model: Vec<Triangle>,
    pub(super) stock: Region,
    /// The mesh of the stock, where its top is not flat.
    pub(super) facets: Vec<Triangle>,
    /// The box round the stock.
    lim: [f64; 4],
    /// The X and the Y of the edges, crests, walls and rims.
    pub(super) marks: (Vec<f64>, Vec<f64>),
}

fn ring(p: Vec<Point2>) -> Region {
    Region::new(vec![Loop::new(p).expect("a loop")]).expect("a region")
}
fn rect(x0: f64, x1: f64, y0: f64, y1: f64) -> Region {
    ring(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)])
}

impl Job {
    pub(super) fn new(set: &'static str, g: &mut Rng, e: &End) -> Self {
        let lim = [-HALF, HALF, -HALF, HALF];
        let marks = (vec![-HALF, HALF, 0.0], vec![-HALF, HALF, 0.0]);
        let mut job = Self { set, moves: Vec::new(), model: Vec::new(), stock: rect(-HALF, HALF, -HALF, HALF), facets: Vec::new(), lim, marks };
        match set {
            "part" | "open" | "two" => job.finished_part(g, e),
            "plate" => {
                let z = g.pick(&[4.0, 5.5, 7.0]);
                job.model = Body { line: vec![(-HALF, z), (HALF, z)], y0: -HALF, y1: HALF, z0: 0.0 }.facets(g, true);
                feeds(g, z, e, &mut job.moves);
            }
            "bar" => {
                let (r, half) = (14.0, 15.0);
                let turn = |p: Point3| Point3::new(p.z - half, p.y, TOP - r - p.x);
                job.facets = cylinder(2.0 * r, 2.0 * half, 64).facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect();
                job.stock = rect(-half, half, -r, r);
                job.lim = [-half, half, -r, r];
                job.marks = (vec![-half, half, 0.0], vec![-r, r, 0.0]);
                feeds(g, 1.0, e, &mut job.moves);
            }
            "round" => {
                let turn = |k: i32| std::f64::consts::TAU * f64::from(k) / 64.0;
                job.stock = ring((0..64).map(|k| Point2::new(HALF * turn(k).cos(), HALF * turn(k).sin())).collect());
                feeds(g, 1.0, e, &mut job.moves);
            }
            _ => {
                job.facets = Body { line: vec![(-HALF, 5.0), (HALF, TOP)], y0: -HALF, y1: HALF, z0: 0.0 }.facets(g, true);
                feeds(g, 1.0, e, &mut job.moves);
            }
        }
        job
    }

    fn finished_part(&mut self, g: &mut Rng, e: &End) {
        let (x0, x1) = if g.unit() < 0.6 { (-HALF, HALF) } else { (-HALF + 4.0, HALF - 3.0) };
        let (y0, y1) = if g.unit() < 0.6 { (-HALF, HALF) } else { (-HALF + 5.0, HALF - 4.0) };
        let mut bodies = vec![Body { line: line(g, x0, x1), y0, y1, z0: 0.0 }];
        if self.set == "two" {
            // A second shell: a slab that hangs over the first one, or a block beside it.
            if g.unit() < 0.5 {
                bodies[0].line = vec![(x0, 2.0), (x1, 2.0)];
                let mut slab = line(g, x0 + 5.0, x1 - 3.0);
                slab.iter_mut().for_each(|p| p.1 = p.1.max(4.0));
                bodies.push(Body { line: slab, y0, y1, z0: 3.0 });
            } else {
                bodies[0].line = line(g, x0, -1.0);
                bodies.push(Body { line: line(g, 1.0, x1), y0, y1, z0: 0.0 });
            }
        }
        for b in &bodies {
            self.model.extend(b.facets(g, self.set != "open"));
            self.marks.0.extend(b.line.iter().map(|p| p.0));
            self.marks.1.extend([b.y0, b.y1]);
        }
        finish(g, &bodies, e, &mut self.moves);
    }

    /// The top of the raw stock; `None` is air.
    fn top(&self, x: f64, y: f64) -> Option<f64> {
        match self.set {
            "bar" => (196.0 - y * y > 0.0).then(|| TOP - 14.0 + (196.0 - y * y).sqrt()),
            "round" => (x * x + y * y < HALF * HALF).then_some(TOP),
            "wedge" => Some(5.0 + 5.0 * (x + HALF) / (2.0 * HALF)),
            _ => Some(TOP),
        }
    }
}
