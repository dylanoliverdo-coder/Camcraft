//! #9658: random jobs of a ball and a bull nose with one rapid, straight down, sideways or on a slope, against a height
//! field of our own. The field shares no code with the law. At each point of a fine grid it takes
//! the lowest that each cutter came there, with the profile written down here once more, and for
//! the rapid the same. What stands over the rapid is metal that it goes through.
//!
//! The pin runs a small set. `RAPID_FIELD=<kind>:<first>:<count>:<file>` writes one line for each job of a
//! larger set to the file, so that two trees can be compared job by job.
//!
//! Provenance: our own fixtures; the profiles are plane geometry (a ball, a corner arc).
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_capsule, peak, rest).

use super::sideways_rapids::{at, rect};
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

type P3 = (f64, f64, f64);

/// Half the side of the stock, its top, and the top of the part in it (where there is one).
const HALF: f64 = 12.0;
const TOP: f64 = 10.0;
const PART: f64 = 4.0;
const TOL: f64 = 0.01;
/// Metal less deep than this is not a hit: five times the tolerance.
const HIT: f64 = 0.05;

/// SplitMix64.
struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
    fn within(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
}

/// A tool, and how high its end stands over its tip at each distance from its axis.
struct Shape {
    name: &'static str,
    geom: ToolGeom,
    cutter: Cutter,
    /// In steps of [`STEP`], from the axis to the rim.
    rise: Vec<f64>,
}
const STEP: f64 = 0.002;

impl Shape {
    fn new(name: &'static str, geom: ToolGeom, cutter: Cutter, rise: impl Fn(f64) -> f64) -> Self {
        let n = (geom.radius / STEP).ceil() as usize + 1;
        Self { name, geom, cutter, rise: (0..=n).map(|k| rise((k as f64 * STEP).min(geom.radius))).collect() }
    }
    fn at(&self, rho: f64) -> f64 {
        let k = rho / STEP;
        let i = (k as usize).min(self.rise.len() - 2);
        self.rise[i] + (self.rise[i + 1] - self.rise[i]) * (k - i as f64).min(1.0)
    }
}

fn shapes() -> Vec<Shape> {
    let r = 3.0;
    let g = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 20.0, shank_radius: r, shank_len: 20.0, holder_radius: r, holder_len: 1.0 };
    let flat = Cutter::flat(&g);
    let arc = |flat: f64, c: f64| move |rho: f64| if rho <= flat { 0.0 } else { c - (c * c - (rho - flat).powi(2)).max(0.0).sqrt() };
    vec![
        Shape::new("bull", g, Cutter { corner_r: 1.0, ..flat }, arc(r - 1.0, 1.0)),
        Shape::new("ball", g, Cutter { corner_r: r, ..flat }, arc(0.0, r)),
    ]
}

/// The lowest that the end of the tool stands over `q` on the way `a -> b`, with its body `r` wide.
fn lowest(s: &Shape, r: f64, (a, b): (P3, P3), q: (f64, f64)) -> f64 {
    let (dx, dy, dz) = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    let len2 = dx * dx + dy * dy;
    let far2 = |t: f64| (a.0 + dx * t - q.0).powi(2) + (a.1 + dy * t - q.1).powi(2);
    if len2 < 1e-12 {
        let d2 = far2(0.0);
        return if d2 > r * r { f64::INFINITY } else { a.2.min(b.2) + s.at(d2.sqrt()) };
    }
    let mid = ((q.0 - a.0) * dx + (q.1 - a.1) * dy) / len2;
    let off2 = far2(mid);
    if off2 > r * r {
        return f64::INFINITY;
    }
    let half = ((r * r - off2) / len2).sqrt();
    let (mut lo, mut hi) = ((mid - half).max(0.0), (mid + half).min(1.0));
    if lo > hi {
        return f64::INFINITY;
    }
    let z = |t: f64| a.2 + dz * t + s.at(far2(t).sqrt().min(r));
    for _ in 0..30 {
        let (u, v) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if z(u) <= z(v) { hi = v } else { lo = u }
    }
    z(lo).min(z(hi)).min(z(0.5 * (lo + hi)))
}

struct Job {
    moves: Vec<Move>,
    part: bool,
}

/// How deep the last move, a rapid, goes through what the moves before it left, and over what area.
/// Below 0 it is the air under the tool. `cell` is the side of a cell of the grid.
fn depth(s: &Shape, moves: &[Move], cell: f64) -> (f64, f64) {
    let ends = |m: &Move| ((m.from.x, m.from.y, m.from.z), (m.to.x, m.to.y, m.to.z));
    let (rapid, cuts) = moves.split_last().expect("a rapid");
    let (a, b) = ends(rapid);
    let r = s.geom.radius - TOL;
    let span = |a: f64, b: f64| ((a.min(b) - r).max(-HALF), (a.max(b) + r).min(HALF));
    let ((x0, x1), (y0, y1)) = (span(a.0, b.0), span(a.1, b.1));
    let (mut deep, mut area) = (f64::NEG_INFINITY, 0.0);
    let count = |lo: f64, hi: f64| if hi > lo { ((hi - lo) / cell).ceil() as usize } else { 0 };
    let (nx, ny) = (count(x0, x1), count(y0, y1));
    for ix in 0..nx {
        for iy in 0..ny {
            let q = (x0 + (x1 - x0) * (ix as f64 + 0.5) / nx as f64, y0 + (y1 - y0) * (iy as f64 + 0.5) / ny as f64);
            let tool = lowest(s, r, (a, b), q);
            if tool >= TOP {
                deep = deep.max(TOP - tool.min(1e3));
                continue;
            }
            let left = cuts.iter().map(|m| lowest(s, s.geom.radius, ends(m), q)).fold(TOP, f64::min);
            deep = deep.max(left - tool);
            if left - tool > HIT {
                area += cell * cell;
            }
        }
    }
    (deep, area)
}

/// The kinds of job: `D` straight down, `A` across (sideways or slanted), `P` both over a part.
fn job(kind: char, seed: u64, s: &Shape) -> Job {
    let mut g = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ kind as u64);
    let part = kind == 'P';
    let mut moves: Vec<Move> = Vec::new();
    let clear = |a: P3, b: P3| {
        !part
            || (0..=40).all(|k| {
                let t = f64::from(k) / 40.0;
                a.2 + (b.2 - a.2) * t >= PART + 0.02 || a.0 + (b.0 - a.0) * t <= -(s.geom.radius + 0.02)
            })
    };
    if g.unit() < 0.35 {
        let z = g.within(6.0, 9.8);
        let mut y = -HALF;
        while y <= HALF {
            moves.push(at(MoveKind::Feed, (-20.0, y, z), (20.0, y, z)));
            y += 1.2 * s.geom.radius;
        }
    }
    for _ in 0..=(g.unit() * 5.0) as usize {
        for _ in 0..50 {
            let a = (g.within(-15.0, 15.0), g.within(-15.0, 15.0), g.within(2.0, 9.9));
            let b = match g.unit() {
                u if u < 0.5 => (g.within(-15.0, 15.0), g.within(-15.0, 15.0), g.within(2.0, 9.9)),
                u if u < 0.9 => (g.within(-15.0, 15.0), g.within(-15.0, 15.0), a.2),
                _ => (a.0, a.1, a.2 - g.within(0.5, 2.0)),
            };
            if clear(a, b) {
                moves.push(at(MoveKind::Feed, a, b));
                break;
            }
        }
    }
    let down = kind == 'D' || (kind != 'A' && g.unit() < 0.5);
    let a = (g.within(-13.0, 13.0), g.within(-13.0, 13.0));
    let (turn, len) = (g.within(0.0, std::f64::consts::TAU), g.within(0.5, 12.0));
    let b = if down { a } else { (a.0 + len * turn.cos(), a.1 + len * turn.sin()) };
    let up = if !down && g.unit() < 0.5 { g.within(0.2, 3.0) } else { 0.0 };
    // The height at which the rapid just touches what is left, and then a little under or over it.
    moves.push(at(MoveKind::Rapid, (a.0, a.1, 0.0), (b.0, b.1, up)));
    let touch = depth(s, &moves, 0.3).0;
    let z = if touch.is_finite() { touch.clamp(0.5, TOP) } else { 5.0 } + g.within(-1.5, 0.7);
    let from = if down { if g.unit() < 0.8 { 20.0 } else { z + g.within(0.1, 3.0) } } else { z };
    let rapid = at(MoveKind::Rapid, (a.0, a.1, from), (b.0, b.1, z + up));
    if let Some(last) = moves.last_mut() {
        *last = rapid;
    }
    Job { moves, part }
}

fn held(s: &Shape, job: &Job) -> bool {
    let (stock, model) = (rect(HALF), part());
    let cx = VerifyContext {
        region: &stock,
        stock: Some(&stock),
        model: job.part.then_some(&model[..]),
        tool: &s.geom,
        cutter: Some(s.cutter),
        mode: if job.part { Mode::Envelope } else { Mode::Area },
        stock_top_z: TOP,
        clearance_z: 20.0,
        gouge_tol: TOL,
        z_tol: 1e-3,
        ..Default::default()
    };
    let at = job.moves.len() - 1;
    verify(&Toolpath { moves: job.moves.clone(), ..Toolpath::default() }, &cx).contains(&Warning::RapidInStock { at })
}

/// A plate for the right half of the stock.
fn part() -> Vec<Triangle> {
    cube(Point3::new(0.0, -HALF, 0.0), Point3::new(HALF, HALF, PART)).facets.to_vec()
}

/// No rapid of the set goes through metal without a finding, and most of the clear ones have none.
#[test]
fn no_random_rapid_goes_through_metal_without_a_finding() {
    let shapes = shapes();
    let (mut hits, mut clear, mut refused) = (0, 0, 0);
    for (kind, count) in [('D', 25), ('A', 10), ('P', 10)] {
        for s in &shapes {
            for seed in 0..count {
                let job = job(kind, seed, s);
                let ((deep, area), held) = (depth(s, &job.moves, 0.1), held(s, &job));
                assert!(held || deep <= HIT, "{kind} {seed} {}: {deep} mm deep over {area} mm2: {:?}", s.name, job.moves);
                hits += usize::from(deep > HIT);
                clear += usize::from(deep < -HIT);
                refused += usize::from(deep < -HIT && held);
            }
        }
    }
    assert!(hits > 50 && clear > 15, "both kinds are met: {hits} hits, {clear} clear");
    assert!(refused * 4 < clear, "{refused} of {clear} clear rapids are refused");
}

/// One line for each job: kind, seed, tool, held or not, depth, area.
#[test]
fn a_larger_set_is_written_when_asked() {
    use std::io::Write;
    let Ok(ask) = std::env::var("RAPID_FIELD") else { return };
    let mut ask = ask.splitn(4, ':');
    let kind = ask.next().and_then(|k| k.chars().next()).expect("a kind");
    let first: u64 = ask.next().and_then(|n| n.parse().ok()).expect("the first seed");
    let count: u64 = ask.next().and_then(|n| n.parse().ok()).expect("a count");
    let mut out = std::fs::File::create(ask.next().expect("a file")).expect("the file");
    let shapes = shapes();
    for seed in first..first + count {
        for s in &shapes {
            let job = job(kind, seed, s);
            let (deep, area) = depth(s, &job.moves, 0.05);
            writeln!(out, "{kind} {seed} {} {} {deep:.4} {area:.4}", s.name, u8::from(held(s, &job))).expect("a line");
        }
    }
}
