//! #10189 as a class: random stepped holes under an M8 x 1.25 tap, judged by
//! the drawing of the hole and not by a mesh. A tap that enters a wall nearer
//! than the one of the hole it is meant for must not post.
//!
//! `CAMCRAFT_TAP_JOBS=<n>` sets the count of the jobs (the proof of the PR ran
//! 2,400), and `CAMCRAFT_TAP_LEDGER=<file>` writes one line for each job.
//! Provenance: our own shapes; the core of M8 x 1.25 is 6.647 mm (ISO 724).

use super::*;
use camcraft_app::posting;

const OUTER: f64 = 18.0;
const FLOOR: f64 = -6.0;
/// Half the thread's 8.0 mm.
const MAJOR: f64 = 4.0;

struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n - 1)
    }
}

/// One length of the hole, from the top down: Z and radius at its two ends.
#[derive(Clone, Copy, Debug)]
struct Length {
    hi: f64,
    lo: f64,
    r_hi: f64,
    r_lo: f64,
}

#[derive(Debug)]
struct Drawn {
    kind: &'static str,
    hole: Vec<Length>,
    /// The radius of the hole that the user wants to tap.
    meant: f64,
    nominal: bool,
    record: Hole,
    /// Where the tap stops.
    to: f64,
    sides: usize,
    /// A cross slot: its two heights, and the inner corner it has at 4.0 mm.
    cross: Option<(f64, f64, bool)>,
}

fn draw(seed: u64) -> Drawn {
    let mut g = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..4 {
        g.unit();
    }
    let own = g.within(3.38, 3.5);
    let small = g.within(3.335, own - 0.02);
    let (a, b) = (g.within(13.0, 16.0), g.within(6.0, 10.0));
    let straight = |hi: f64, lo: f64, r: f64| Length { hi, lo, r_hi: r, r_lo: r };
    let slope = |hi: f64, lo: f64, r_hi: f64, r_lo: f64| Length { hi, lo, r_hi, r_lo };
    let wide = g.within(4.2, 6.0);
    let narrow_bore = if g.pick(3) == 0 { MAJOR } else { g.within(own + 0.05, 3.98) };
    let high = g.within(1.0, 3.0);
    let (kind, hole) = match g.pick(9) {
        0 => ("one hole", vec![straight(TOP, FLOOR, own)]),
        1 => ("smaller lower hole", vec![straight(TOP, b, own), straight(b, FLOOR, small)]),
        2 => ("counterbore over the thread", vec![straight(TOP, a, wide), straight(a, FLOOR, own)]),
        3 => ("counterbore inside the thread", vec![straight(TOP, a, narrow_bore), straight(a, FLOOR, own)]),
        4 => ("cone to a smaller hole", vec![straight(TOP, b, own), slope(b, b - high, own, small), straight(b - high, FLOOR, small)]),
        5 => ("cone into the hole", vec![slope(TOP, TOP - high, narrow_bore, own), straight(TOP - high, FLOOR, own)]),
        6 => ("wider lower hole", vec![straight(TOP, b, own), straight(b, FLOOR, narrow_bore)]),
        7 => ("counterbore over the thread, smaller lower hole", vec![straight(TOP, a, wide), straight(a, b, own), straight(b, FLOOR, small)]),
        _ => ("counterbore inside the thread, smaller lower hole", vec![straight(TOP, a, narrow_bore), straight(a, b, own), straight(b, FLOOR, small)]),
    };
    // Clear of each step by 0.4 mm or more, on the two sides of `b`.
    let to = if g.pick(2) == 0 { g.within(b + 0.4, a - 1.0) } else { g.within(1.0, b - high - 0.4) };
    let i = hole.iter().position(|l| l.r_hi == own && l.r_lo == own).expect("the hole that is meant");
    let nominal = g.pick(2) == 0;
    let entry_z = if g.pick(2) == 0 { TOP } else { hole[i].hi };
    let floor_z = [hole[i].lo, to, FLOOR][g.pick(3)].min(entry_z - 1.0);
    let radius = if nominal { MAJOR } else { own };
    let record = Hole { radius, entry_z: if nominal { TOP } else { entry_z }, floor_z, ..super::hole(own) };
    // A cross slot in a straight length, clear of its ends.
    let l = hole[g.pick(hole.len())];
    let cross = (g.pick(3) == 0 && l.r_hi == l.r_lo && l.hi - l.lo > 2.5).then(|| (l.hi - 0.6, l.hi - 2.1, l.r_hi < MAJOR - 0.01 && g.pick(2) == 0));
    Drawn { kind, hole, meant: own, nominal, record, to, sides: [32, 48, 96][g.pick(3)], cross }
}

/// The judge: it reads the drawing only. Wrong is a tap that goes into a wall
/// nearer the axis than the hole that is meant, by more than 0.01 mm.
fn is_wrong(d: &Drawn) -> bool {
    d.hole.iter().filter(|l| l.hi > d.to).any(|l| {
        let end = l.lo.max(d.to);
        let at_end = l.r_hi + (l.r_lo - l.r_hi) * (l.hi - end) / (l.hi - l.lo);
        l.r_hi.min(at_end) < d.meant - 0.01
    })
}

/// The round block with the hole and its cross slot.
fn part(d: &Drawn) -> Mesh {
    let n = d.sides;
    let at = |k: usize, r: f64, z: f64| {
        let a = (k % n) as f64 * std::f64::consts::TAU / n as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut f: Vec<Triangle> = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, e: Point3| {
        for t in [Triangle::new(a, b, c), Triangle::new(a, c, e)] {
            let m = (t.b - t.a).cross(t.c - t.a);
            if m.dot(m) > 1e-18 {
                f.push(t);
            }
        }
    };
    let open = n / 8; // the sides that the slot takes
    // The hole from the top down, cut at the heights of the slot.
    let mut bore: Vec<(f64, f64)> = Vec::new();
    for l in &d.hole {
        bore.push((l.r_hi, l.hi));
        if let Some((hi, lo, _)) = d.cross.filter(|c| c.0 < l.hi && c.1 > l.lo) {
            bore.extend([(l.r_hi, hi), (l.r_hi, lo)]);
        }
        bore.push((l.r_lo, l.lo));
    }
    let slot = |k: usize, z0: f64, z1: f64| d.cross.is_some_and(|(hi, lo, _)| k < open && z0 <= hi && z1 >= lo && z0 > z1);
    for k in 0..n {
        for w in bore.windows(2) {
            let ((r0, z0), (r1, z1)) = (w[0], w[1]);
            if !slot(k, z0, z1) {
                quad(at(k, r0, z0), at(k + 1, r0, z0), at(k + 1, r1, z1), at(k, r1, z1));
            }
        }
        let (r_end, _) = bore[bore.len() - 1];
        quad(at(k, r_end, FLOOR), at(k + 1, r_end, FLOOR), at(k + 1, 0.0, FLOOR), at(k, 0.0, FLOOR));
        quad(at(k, OUTER, TOP), at(k + 1, OUTER, TOP), at(k + 1, bore[0].0, TOP), at(k, bore[0].0, TOP));
        quad(at(k, 0.0, BOTTOM), at(k + 1, 0.0, BOTTOM), at(k + 1, OUTER, BOTTOM), at(k, OUTER, BOTTOM));
        let mut side = vec![BOTTOM];
        side.extend(d.cross.iter().flat_map(|c| [c.1, c.0]));
        side.push(TOP);
        for w in side.windows(2) {
            if !slot(k, w[1], w[0]) {
                quad(at(k, OUTER, w[0]), at(k + 1, OUTER, w[0]), at(k + 1, OUTER, w[1]), at(k, OUTER, w[1]));
            }
        }
    }
    if let Some((hi, lo, corner)) = d.cross {
        let r = d.hole.iter().find(|l| l.hi > hi && l.lo < lo).expect("the length of the slot").r_hi;
        let mut out = vec![r];
        out.extend(corner.then_some(MAJOR));
        out.push(OUTER);
        for w in out.windows(2) {
            for k in 0..open {
                quad(at(k, w[0], lo), at(k, w[1], lo), at(k + 1, w[1], lo), at(k + 1, w[0], lo));
                quad(at(k, w[1], hi), at(k, w[0], hi), at(k + 1, w[0], hi), at(k + 1, w[1], hi));
            }
            quad(at(0, w[0], lo), at(0, w[0], hi), at(0, w[1], hi), at(0, w[1], lo));
            quad(at(open, w[0], hi), at(open, w[0], lo), at(open, w[1], lo), at(open, w[1], hi));
        }
    }
    Mesh::from_facets(f)
}

/// What holds the program of `d`, or `None` where it posts.
fn held(d: &Drawn) -> Option<String> {
    let world = new_world();
    let mut h = History::default();
    let tap = catalog().into_iter().find(|(n, _)| *n == "TAP-M8").map(|(_, t)| t).expect("catalog tap");
    h.execute(&world, AddTool::new(&world, "TAP-M8", tap).expect("tap"));
    h.execute(&world, ImportModel::from_mesh("block", part(d)));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "block".into() }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let mut params = tap_params(d.record.radius, Some(d.to));
    if let OpParams::Drill { holes, .. } = &mut params {
        *holes = vec![d.record];
    }
    h.execute(&world, CreateOperation::new(&world, "Op1", "TAP-M8", SrcRef::Entity("block".into()), params).expect("create"));
    match GenerateOperation::new(&world, "Op1") {
        Ok(c) => h.execute(&world, c),
        Err(e) => return Some(e.to_string()),
    };
    posting::post_setup_unwritten(&world).err()
}

/// The part is closed (each edge is used one time in each direction) and its
/// facets look out of the metal.
fn is_closed(m: &Mesh) -> bool {
    let key = |p: &Point3| [p.x, p.y, p.z].map(|v| (v * 1e6).round() as i64);
    let mut edges = std::collections::HashMap::new();
    for t in m.facets.iter() {
        let c = [key(&t.a), key(&t.b), key(&t.c)];
        for k in 0..3 {
            *edges.entry((c[k], c[(k + 1) % 3])).or_insert(0i32) += 1;
        }
    }
    let volume: f64 = m.facets.iter().map(|t| t.a.x * (t.b.y * t.c.z - t.b.z * t.c.y) - t.a.y * (t.b.x * t.c.z - t.b.z * t.c.x) + t.a.z * (t.b.x * t.c.y - t.b.y * t.c.x)).sum();
    volume > 0.0 && edges.iter().all(|((a, b), n)| edges.get(&(*b, *a)) == Some(n))
}

#[test]
fn no_random_tap_into_a_smaller_wall_posts() {
    let jobs: u64 = std::env::var("CAMCRAFT_TAP_JOBS").ok().and_then(|v| v.parse().ok()).unwrap_or(80);
    let rows: Vec<(u64, Drawn, Option<String>)> = std::thread::scope(|s| {
        let lanes: Vec<_> = (0..4)
            .map(|lane| {
                s.spawn(move || {
                    (1..=jobs)
                        .filter(|n| n % 4 == lane)
                        .map(|n| {
                            let d = draw(n);
                            assert!(is_closed(&part(&d)), "job {n}: the part is open: {d:?}");
                            let why = held(&d);
                            (n, d, why)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        lanes.into_iter().flat_map(|l| l.join().expect("a lane")).collect()
    });
    if let Ok(file) = std::env::var("CAMCRAFT_TAP_LEDGER") {
        let line = |(n, d, why): &(u64, Drawn, Option<String>)| {
            let record = if d.nominal { "nominal" } else { "drill" };
            let right = if is_wrong(d) { "wrong" } else { "right" };
            format!("{n}\t{}\t{record}\t{}\t{right}\t{}", d.kind, d.cross.is_some(), why.as_deref().map_or("posts", |w| w.lines().next().unwrap_or("held")))
        };
        std::fs::write(file, rows.iter().map(line).collect::<Vec<_>>().join("\n")).expect("the ledger");
    }
    let wrong = rows.iter().filter(|(_, d, _)| is_wrong(d)).count();
    assert!(wrong * 5 > rows.len() && wrong * 5 < rows.len() * 4, "the two sides are drawn: {wrong} of {}", rows.len());
    let silent: Vec<_> = rows.iter().filter(|(_, d, why)| is_wrong(d) && why.is_none()).map(|(n, d, _)| format!("job {n} posts: {d:?}")).collect();
    assert!(silent.is_empty(), "{} of {wrong}:\n{}", silent.len(), silent.join("\n"));
    // The limit of the decision file: two walls that the thread meets, and a
    // record at the nominal radius that names neither.
    let limit = |d: &Drawn| d.nominal && (d.kind.starts_with("counterbore inside the thread") || d.kind == "wider lower hole");
    // The core reading itself holds some taps past a cross slot, as it did
    // before #10189: the ledger of the PR compares those job by job.
    let lost: Vec<_> = rows
        .iter()
        .filter(|(_, d, _)| !is_wrong(d) && !limit(d) && d.cross.is_none())
        .filter_map(|(n, d, why)| why.as_ref().map(|w| format!("job {n} is right, and held: {w}: {d:?}")))
        .collect();
    assert!(lost.is_empty(), "{}:\n{}", lost.len(), lost.join("\n"));
}
