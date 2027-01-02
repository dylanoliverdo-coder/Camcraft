//! #10189 as a class: a lower hole of any shape under the round hole that is
//! tapped, in one part or in two plates. Polygons, slots, a D, stepped, threaded
//! and leaning holes, holes off the axis or partly under the tapped one; and right
//! holes with a draft, leaning triangles, coarse or different meshes.
//!
//! The judge reads the drawing only (the true distance from the axis to the
//! metal), never a mesh, and shares no code with the check. Each refusal that
//! names a way round is taken at its word: the job must post that way.
//!
//! `CAMCRAFT_TAP_SHAPE_JOBS=<n>` sets the count of the random jobs, and
//! `CAMCRAFT_TAP_SHAPE_LEDGER=<file>` writes one line for each.
//! Provenance: our own shapes; thread cores by ISO 724.

use super::*;
use camcraft_app::posting;
use std::f64::consts::{PI, TAU};

type P2 = [f64; 2];

const STEP: f64 = 12.0;
/// The lower end of the groove between the two holes of one part.
const GROOVE: f64 = 11.0;
const DEEP: f64 = 4.0;

/// A closed outline that each ray from `c` meets one time, in the order of the angle.
#[derive(Clone, Debug)]
struct Outline {
    c: P2,
    p: Vec<P2>,
}

impl Outline {
    fn round(c: P2, r: f64, n: usize, turn: f64) -> Self {
        let p = (0..n).map(|k| turn + k as f64 * TAU / n as f64).map(|a| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect();
        Self { c, p }
    }
    fn slot(half: f64, len: f64, turn: f64) -> Self {
        let end = |x: f64, from: f64| (0..=24).map(move |k| from + f64::from(k) * PI / 24.0).map(move |a| [x + half * a.cos(), half * a.sin()]);
        let spin = |q: P2| [q[0] * turn.cos() - q[1] * turn.sin(), q[0] * turn.sin() + q[1] * turn.cos()];
        Self { c: [0.0; 2], p: end(len, -PI / 2.0).chain(end(-len, PI / 2.0)).map(spin).collect() }
    }
    fn d_shape(r: f64, flat: f64, turn: f64) -> Self {
        let a = (flat / r).acos();
        let p = (0..=90).map(|k| turn + a + (TAU - 2.0 * a) * f64::from(k) / 90.0).map(|a| [r * a.cos(), r * a.sin()]).collect();
        Self { c: [0.0; 2], p }
    }
    fn moved(&self, d: P2) -> Self {
        let by = |q: &P2| [q[0] + d[0], q[1] + d[1]];
        Self { c: by(&self.c), p: self.p.iter().map(by).collect() }
    }
}

fn up(p: P2, z: f64) -> Point3 {
    Point3::new(p[0], p[1], z)
}

/// The hole wall between `hi` at `z0` and `lo` at `z1`, corner to corner.
fn wall(f: &mut Vec<Triangle>, hi: &Outline, lo: &Outline, z0: f64, z1: f64) {
    let n = hi.p.len();
    for k in 0..n {
        let (a, b, c, d) = (up(hi.p[k], z0), up(hi.p[(k + 1) % n], z0), up(lo.p[(k + 1) % n], z1), up(lo.p[k], z1));
        f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    }
}

/// The level face at `z` between `inner` and `outer`, zipped by the angle about
/// the centre of `inner`. `top`: it looks up.
fn face(f: &mut Vec<Triangle>, inner: &Outline, outer: &Outline, z: f64, top: bool) {
    let c = inner.c;
    let sorted = |o: &Outline| {
        let mut p: Vec<(f64, P2)> = o.p.iter().map(|q| ((q[1] - c[1]).atan2(q[0] - c[0]), *q)).collect();
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        p
    };
    let (a, b) = (sorted(inner), sorted(outer));
    let turn = |v: &[(f64, P2)], k: usize| v[k % v.len()].0 + TAU * (k / v.len()) as f64;
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let (p, q) = (a[i % a.len()].1, b[j % b.len()].1);
        let inner_next = j >= b.len() || (i < a.len() && turn(&a, i + 1) <= turn(&b, j + 1));
        let r = if inner_next { a[(i + 1) % a.len()].1 } else { b[(j + 1) % b.len()].1 };
        if inner_next { i += 1 } else { j += 1 }
        f.push(if top { Triangle::new(up(p, z), up(q, z), up(r, z)) } else { Triangle::new(up(p, z), up(r, z), up(q, z)) });
    }
}

/// The outlines of a hole from the top down, each with its height.
type Hollow = Vec<(Outline, f64)>;

/// A body with `hollow` through it, 18 mm in radius about the centre of its top.
fn body(hollow: &Hollow, lean_mesh: bool) -> Vec<Triangle> {
    let (first, last) = (&hollow[0], &hollow[hollow.len() - 1]);
    let rim = Outline::round(first.0.c, 18.0, 96, 0.01);
    let mut f = Vec::new();
    for w in hollow.windows(2) {
        let ((hi, z0), (lo, z1)) = (&w[0], &w[1]);
        if z0 == z1 {
            // A step: the metal is between the two outlines, and the wider one says
            // on which side it looks.
            let wide = |o: &Outline| o.p.iter().map(|q| (q[0] - o.c[0]).hypot(q[1] - o.c[1])).fold(0.0, f64::max);
            if wide(hi) > wide(lo) { face(&mut f, lo, hi, *z0, true) } else { face(&mut f, hi, lo, *z0, false) }
        } else if lean_mesh {
            let n = hi.p.len();
            for k in 0..n {
                let (a, b, c, d) = (up(hi.p[k], *z0), up(hi.p[(k + 1) % n], *z0), up(lo.p[k], *z1), up(lo.p[(k + 1) % n], *z1));
                f.extend([Triangle::new(a, b, c), Triangle::new(c, b, d)]);
            }
        } else {
            wall(&mut f, hi, lo, *z0, *z1);
        }
    }
    face(&mut f, &first.0, &rim, first.1, true);
    face(&mut f, &last.0, &rim, last.1, false);
    wall(&mut f, &rim, &rim, last.1, first.1);
    f
}

#[derive(Clone, Debug)]
struct Shape {
    kind: String,
    upper: Hollow,
    lower: Hollow,
    /// The lower hole is in a plate of its own.
    plates: bool,
    lean_mesh: bool,
    tap: &'static str,
    core: f64,
    record: f64,
    /// The whole part stands off the axis of the record.
    off: P2,
    /// The true distance from the axis to the nearest metal that the tap passes,
    /// and the radius of the hole that is meant.
    metal: f64,
    meant: f64,
}

impl Shape {
    fn is_wrong(&self) -> bool {
        self.metal < self.meant - 0.01
    }

    fn parts(&self) -> Vec<Mesh> {
        let at = |h: &Hollow| -> Hollow { h.iter().map(|(o, z)| (o.moved(self.off), *z)).collect() };
        let (upper, lower) = (at(&self.upper), at(&self.lower));
        let meshes = if lower.is_empty() {
            vec![body(&upper, self.lean_mesh)]
        } else if self.plates {
            vec![body(&upper, self.lean_mesh), body(&lower, self.lean_mesh)]
        } else {
            let groove = Outline::round(self.off, 9.0, 64, 0.0);
            let low = lower.iter().map(|(o, z)| (o.clone(), z.min(GROOVE)));
            vec![body(&upper.iter().cloned().chain([(groove.clone(), STEP), (groove, GROOVE)]).chain(low).collect(), self.lean_mesh)]
        };
        meshes.into_iter().map(Mesh::from_facets).collect()
    }

    /// What holds the program with the record `radius` and a tap to `to`; `None`
    /// where it posts.
    fn held(&self, radius: f64, to: f64) -> Option<String> {
        let world = new_world();
        let mut h = History::default();
        let tool = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        h.execute(&world, AddTool::new(&world, self.tap, tool(self.tap)).expect("tap"));
        let d = 2.0 * self.core;
        let bit = Tool { diameter: d, shank_d: d, flute_len: 40.0, ..tool("DR-0680") };
        h.execute(&world, AddTool::new(&world, "DRILL", bit).expect("drill"));
        for (k, m) in self.parts().into_iter().enumerate() {
            assert!(is_closed(&m), "the part is open: {self:?}");
            h.execute(&world, ImportModel::from_mesh(&format!("part{k}"), m));
        }
        let at = Location { pos: Point3::new(0.0, 0.0, BOTTOM), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM }, at).expect("stock"));
        // The drill ahead is as wide as the core and clears each hole that the core
        // clears, so the tap is what is judged. Its point goes under the tap.
        for (op, tool, how, r, z) in [("Drill1", "DRILL", CycleChoice::Drill, self.core, to - 2.5), ("Op1", self.tap, CycleChoice::Tap, radius, to)] {
            let mut params = tap_params(r, Some(z));
            if let OpParams::Drill { cycle, holes, .. } = &mut params {
                *cycle = how;
                *holes = vec![Hole { floor_z: z, ..hole(r) }];
            }
            h.execute(&world, CreateOperation::new(&world, op, tool, SrcRef::Stock, params).expect("create"));
        }
        for op in ["Drill1", "Op1"] {
            match GenerateOperation::new(&world, op) {
                Ok(c) => h.execute(&world, c),
                Err(e) => return Some(e.to_string()),
            };
        }
        posting::post_setup_unwritten(&world).err()
    }
}

/// Each edge is used one time in each direction, and the facets look out.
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

/// The diameter that a refusal says.
fn named_width(why: &str) -> Option<f64> {
    why.split("the tap passes is ").nth(1)?.split(' ').next()?.parse().ok()
}

fn straight(o: &Outline, hi: f64, lo: f64) -> Hollow {
    vec![(o.clone(), hi), (o.clone(), lo)]
}

const TAPS: [(&str, f64, f64); 2] = [("TAP-M6", 3.0, 2.4587), ("TAP-M8", 4.0, 3.3235)];

/// A shape whose upper hole is round and 6.8 mm, for an M8 tap.
fn m8(kind: &str, lower: &Outline, metal: f64, plates: bool) -> Shape {
    let upper = Outline::round([0.0; 2], 3.4, 96, 0.0);
    Shape {
        kind: kind.to_owned(),
        upper: straight(&upper, TOP, STEP),
        lower: straight(lower, STEP, BOTTOM),
        plates,
        lean_mesh: false,
        tap: "TAP-M8",
        core: 3.3235,
        record: 3.4,
        off: [0.0; 2],
        metal,
        meant: 3.4,
    }
}

/// A polygon with the distance `flat` from its axis to each side.
fn polygon(flat: f64, n: usize, turn: f64) -> Outline {
    Outline::round([0.0; 2], flat / (PI / n as f64).cos(), n, turn)
}

/// Red on 40d5f6b22d: each of these posted.
#[test]
fn a_polygon_a_slot_or_a_d_under_a_round_tapped_hole_is_refused_with_a_way_round() {
    let mut jobs: Vec<(String, Outline)> = [6, 8, 10, 12, 16].map(|n| (format!("{n} sides"), polygon(3.35, n, 0.1))).into();
    jobs.push(("slot".to_owned(), Outline::slot(3.35, 3.0, 0.4)));
    jobs.push(("D".to_owned(), Outline::d_shape(3.6, 3.35, 0.4)));
    for (what, lower) in jobs {
        for plates in [false, true] {
            for record in [3.4, 4.0] {
                let job = m8(&what, &lower, 3.35, plates);
                let what = format!("{what}, two plates {plates}, record {record}");
                let why = job.held(record, DEEP).unwrap_or_else(|| panic!("{what}: the program posts"));
                assert!(why.contains("Op1") && why.contains("cuts past the finish surface") && why.contains("stop it above a smaller hole"), "{what}: {why}");
                assert_eq!(named_width(&why), Some(6.7), "{what}: {why}");
                assert_eq!(job.held(3.35, DEEP), None, "{what}: the diameter that it says");
                assert_eq!(job.held(record, STEP + 1.0), None, "{what}: stopped above");
            }
        }
    }
}

#[test]
fn a_draft_or_leaning_triangles_are_one_hole() {
    // The two right holes of review 6574363498 that `main` posts.
    let at = |k: usize, bands: usize| Outline::round([0.0; 2], 3.425 - 0.025 * k as f64 / bands as f64, 96, 0.0);
    let mut plain = Shape { lower: Vec::new(), ..m8("", &at(0, 1), 3.4, false) };
    for bands in [1, 3, 6] {
        plain.upper = (0..=bands).map(|k| (at(k, bands), TOP + (BOTTOM - TOP) * k as f64 / bands as f64)).collect();
        for record in [3.4, 3.425, 4.0] {
            assert_eq!(plain.held(record, DEEP), None, "{bands} bands, record {record}");
        }
    }
    plain.lean_mesh = true;
    plain.off = [0.02, 0.0];
    for n in [24, 96] {
        let low = Outline::round([0.0; 2], 3.4, n, PI / n as f64);
        plain.upper = vec![(Outline::round([0.0; 2], 3.4, n, 0.0), TOP), (low, BOTTOM)];
        for record in [3.4, 4.0] {
            assert_eq!(plain.held(record, DEEP), None, "{n} sides, record {record}");
        }
    }
}

struct Rng(u64);

impl Rng {
    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        lo + (hi - lo) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.within(0.0, n as f64) as usize).min(n - 1)
    }
}

fn draw(seed: u64) -> Shape {
    let mut g = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..4 {
        g.within(0.0, 1.0);
    }
    let (tap, major, core) = TAPS[g.pick(2)];
    let turn = g.within(0.0, 6.0);
    let mesh = [16, 18, 20, 24, 32, 48, 96, 96][g.pick(8)];
    let off = if g.pick(4) == 0 { g.within(0.0, 0.03) } else { 0.0 };
    // The core has room in the narrowest place, also on a side of a coarse mesh and
    // off the axis, so no other law holds the job.
    let least = core + 0.02 + off;
    let own = least + (core + 0.2) * (1.0 - (PI / 16.0).cos()) + g.within(0.02, 0.15);
    let small = g.within(least, own - 0.012);
    let upper = Outline::round([0.0; 2], own, mesh, g.within(0.0, 6.0));
    let nominal = g.pick(2) == 0;
    let mut s = Shape {
        kind: String::new(),
        upper: straight(&upper, TOP, STEP),
        lower: Vec::new(),
        plates: g.pick(2) == 0,
        lean_mesh: false,
        tap,
        core,
        record: if nominal { major } else { own },
        off: [off * turn.cos(), off * turn.sin()],
        metal: own,
        meant: own,
    };
    let round = |r: f64, n: usize| Outline::round([0.0; 2], r, n, turn);
    let low = |o: Outline| straight(&o, STEP, BOTTOM);
    let fine = [24, 32, 48, 96][g.pick(4)];
    let sides = [6, 8, 10, 12, 16][g.pick(5)];
    let kind = g.pick(18);
    s.kind = match kind {
        0..=2 => { s.lower = low(polygon(small, sides, turn)); s.metal = small; format!("{sides} sides") }
        3 => { s.lower = low(Outline::slot(small, g.within(0.4, 5.0), turn)); s.metal = small; "slot".into() }
        4 => { s.lower = low(Outline::d_shape(g.within(own, own + 0.4), small, turn)); s.metal = small; "D".into() }
        5 => { s.lower = low(round(small, fine)); s.metal = small; "round".into() }
        6 => {
            let (a, b) = (round(own + 0.5, 96), polygon(small, sides, turn));
            s.lower = vec![(a.clone(), STEP), (a.clone(), 9.0), (b.clone(), 9.0), (b, 7.0), (a.clone(), 7.0), (a, BOTTOM)];
            s.metal = small;
            "stepped".into()
        }
        7 => {
            let (crest, root) = (round(small, 96), round(major, 96));
            s.lower = (0..=16).map(|k| (if k % 2 == 0 { root.clone() } else { crest.clone() }, STEP - 0.625 * f64::from(k))).collect();
            s.lower.push((root, BOTTOM));
            s.metal = small;
            "threaded".into()
        }
        8 => {
            // The axis of the lower hole goes `by` to the side on the way that the tap
            // passes.
            let by = own - small;
            let o = round(own, 96);
            s.lower = vec![(o.clone(), STEP), (o.moved([by, 0.0]), DEEP), (o.moved([by, 0.0]), BOTTOM)];
            s.metal = small;
            "leaning".into()
        }
        9 => { let r = own + g.within(0.0, 0.3); s.lower = low(round(r, 96).moved([r - small, 0.0])); s.metal = small; "off the axis".into() }
        10 => { let r = g.within(own, 5.0); s.plates = true; s.lower = low(round(r, 96).moved([g.within(r - 1.0, r + 1.5), 0.0])); s.metal = 0.0; "partly under".into() }
        // The right ones.
        11 => { s.upper = straight(&upper, TOP, BOTTOM); "plain".into() }
        12 => {
            let bands = 1 + g.pick(6);
            let wide = own + g.within(0.0, 0.05);
            s.upper = (0..=bands).map(|k| k as f64 / bands as f64).map(|t| (Outline::round([0.0; 2], wide + t * (own - wide), mesh, 0.3), TOP + t * (DEEP - TOP))).collect();
            s.upper.push((s.upper[bands].0.clone(), BOTTOM));
            if !nominal && g.pick(2) == 0 { s.record = wide; }
            "draft".into()
        }
        13 => { s.upper = vec![(Outline::round([0.0; 2], own, mesh, 0.0), TOP), (Outline::round([0.0; 2], own, mesh, PI / mesh as f64), BOTTOM)]; s.lean_mesh = true; "leaning triangles".into() }
        14 => { s.lower = low(round(own, [16, 18, 20, 24, 32, 48, 96][g.pick(7)])); s.plates = true; "two meshes".into() }
        15 => { s.lower = low(round(g.within(major + 0.1, major + 1.5), fine)); "wider than the thread".into() }
        16 => { s.lower = low(polygon(g.within(own, own + 0.4), sides, turn)); "polygon clear of the hole".into() }
        // The narrow place is the one that the user names.
        _ => { s.lower = low(polygon(small, sides, turn)); (s.record, s.metal, s.meant) = (small, small, small); s.off = [0.0; 2]; "polygon named".into() }
    };
    s
}

#[test]
fn no_random_tap_into_a_smaller_shape_posts() {
    let jobs: u64 = std::env::var("CAMCRAFT_TAP_SHAPE_JOBS").ok().and_then(|v| v.parse().ok()).unwrap_or(72);
    struct Row {
        n: u64,
        s: Shape,
        why: Option<String>,
        /// What each way round gives: the diameter that is named, and a stop above.
        ways: [Option<bool>; 2],
    }
    let row = |n: u64| {
        let s = draw(n);
        let why = s.held(s.record, DEEP);
        let own_law = why.as_deref().is_some_and(|w| w.contains("stop it above"));
        let by_width = why.as_deref().and_then(named_width).map(|d| s.held(d / 2.0, DEEP).is_none());
        let above = (own_law && !s.lower.is_empty()).then(|| s.held(s.record, STEP + 1.0).is_none());
        Row { n, s, why, ways: [by_width, above] }
    };
    let rows: Vec<Row> = std::thread::scope(|t| {
        let lanes: Vec<_> = (0..4).map(|lane| t.spawn(move || (1..=jobs).filter(|n| n % 4 == lane).map(row).collect::<Vec<_>>())).collect();
        lanes.into_iter().flat_map(|l| l.join().expect("a lane")).collect()
    });
    if let Ok(file) = std::env::var("CAMCRAFT_TAP_SHAPE_LEDGER") {
        let line = |r: &Row| {
            let (right, posts) = (if r.s.is_wrong() { "wrong" } else { "right" }, if r.why.is_some() { "held" } else { "posts" });
            let record = if r.s.record == 3.0 || r.s.record == 4.0 { "nominal" } else { "drill" };
            let why = r.why.as_deref().unwrap_or("").replace(['\n', '\t'], " ");
            format!("{}\t{}\t{}\t{record}\t{right}\t{posts}\t{:?}\t{}\t{:?}\t{why}", r.n, r.s.kind, if r.s.plates { "plates" } else { "part" }, r.ways, r.s.upper[0].0.p.len(), r.s.off)
        };
        std::fs::write(file, rows.iter().map(line).collect::<Vec<_>>().join("\n")).expect("the ledger");
    }
    let wrong = rows.iter().filter(|r| r.s.is_wrong()).count();
    assert!(wrong * 5 > rows.len() && wrong * 5 < rows.len() * 4, "the two sides are drawn: {wrong} of {}", rows.len());
    let list = |bad: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| bad(r)).map(|r| format!("job {} ({}, record {}, metal {}, meant {}) {:?}: {:?}", r.n, r.s.kind, r.s.record, r.s.metal, r.s.meant, r.ways, r.why)).collect::<Vec<_>>();
    // The tap's own law says it, not another one that happens to be there. A hole
    // that is partly under the tapped one is in the core of the tap too.
    let said = |r: &Row| r.why.as_deref().is_some_and(|w| r.s.kind == "partly under" || w.contains("stop it above"));
    let silent = list(&|r| r.s.is_wrong() && !said(r));
    assert!(silent.is_empty(), "{} of {wrong} wrong jobs post:\n{}", silent.len(), silent.join("\n"));
    let lost = list(&|r| r.ways.contains(&Some(false)));
    assert!(lost.is_empty(), "{} ways round do not post:\n{}", lost.len(), lost.join("\n"));
}
