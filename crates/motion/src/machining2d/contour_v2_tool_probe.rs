//! #8185 probe: random V2 2D Contours over the tool kinds (a flat end mill,
//! a bull nose, the ball-shaped disc of the kernel) on random walls, inside
//! and outside, with each entry and lead, judged by an oracle of its own:
//! no move in the material comes nearer to a wall than the tool radius or
//! sits below the floor (gouge), each wall point that a disc of the tool
//! radius can touch from the cut side is reached at each level (uncleared),
//! and each refusal carries its name and is truthful: the helix refusal of
//! the flat bottom holds exactly when the helix is wider than that bottom
//! (a Helix entry, or the helix fallback of a Ramp or a Plunge),
//! and each other refusal of a bull nose or a ball is the refusal of the
//! flat end mill of its diameter on the same job (the corner radius takes
//! part in no other law of the V2 2D Contour).
//! `CAMCRAFT_PROBE_CASES` sets the count (12 in the gate) and
//! `CAMCRAFT_PROBE_SEED` the seed. Provenance: our own probe; the distance
//! of plane segments (de Berg et al., Computational Geometry, ch. 1).

use super::super::*;
use crate::geo2d::Loop;
use camcraft_pathkernel::entry::HELIX_CORE;

/// The gouge and the reach tolerances of the oracle (mm).
const GOUGE_TOL: f64 = 0.005;
const REACH_TOL: f64 = 0.02;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A random wall ring: a rectangle, a regular polygon, an L, a star, or a
/// round wall of many facets (two cases in five: the corners of the others
/// keep more than the leave in front of a sharp roughing ring, which V2
/// refuses by name for each tool alike).
fn ring(g: &mut Rng) -> Vec<Point2> {
    if g.next() < 0.4 {
        let (n, rx, ry) = (48 + g.pick(80), g.range(14.0, 30.0), g.range(14.0, 30.0));
        return (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|a| p(rx * a.cos(), ry * a.sin())).collect();
    }
    match g.pick(4) {
        0 => {
            let (w, h) = (g.range(12.0, 30.0), g.range(12.0, 30.0));
            vec![p(-w, -h), p(w, -h), p(w, h), p(-w, h)]
        }
        1 => {
            let (n, r) = (5 + g.pick(8), g.range(14.0, 30.0));
            (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|a| p(r * a.cos(), r * a.sin())).collect()
        }
        2 => {
            let (w, h, cx, cy) = (g.range(22.0, 32.0), g.range(22.0, 32.0), g.range(0.0, 10.0), g.range(0.0, 10.0));
            vec![p(-w, -h), p(w, -h), p(w, cy), p(cx, cy), p(cx, h), p(-w, h)]
        }
        _ => {
            let (n, ro) = (5 + g.pick(4), g.range(24.0, 32.0));
            let ri = ro * g.range(0.7, 0.85);
            (0..2 * n)
                .map(|k| (std::f64::consts::PI * k as f64 / n as f64, if k % 2 == 0 { ro } else { ri }))
                .map(|(a, r)| p(r * a.cos(), r * a.sin()))
                .collect()
        }
    }
}

fn seg_point(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

fn cross(o: Point2, a: Point2, b: Point2) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

/// The exact distance of two plane segments (0 when they cross).
fn seg_seg(a: Point2, b: Point2, c: Point2, d: Point2) -> f64 {
    let (d1, d2, d3, d4) = (cross(c, d, a), cross(c, d, b), cross(a, b, c), cross(a, b, d));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return 0.0;
    }
    seg_point(a, c, d).min(seg_point(b, c, d)).min(seg_point(c, a, b)).min(seg_point(d, a, b))
}

fn edges(ring: &[Point2]) -> impl Iterator<Item = (Point2, Point2)> + '_ {
    (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()]))
}

/// The XY chords of a move, each within 1e-4 of an arc.
fn chords(m: &Move) -> Vec<(Point2, Point2)> {
    let (from, to) = (p(m.from.x, m.from.y), p(m.to.x, m.to.y));
    let Some(arc) = m.arc.as_ref() else { return vec![(from, to)] };
    let c = arc.center;
    let r = (from.x - c.x).hypot(from.y - c.y);
    let (a0, a1) = ((from.y - c.y).atan2(from.x - c.x), (to.y - c.y).atan2(to.x - c.x));
    let tau = std::f64::consts::TAU;
    let mut sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
    if sweep == 0.0 {
        sweep = if arc.ccw { tau } else { -tau };
    }
    let n = ((sweep.abs() / (2.0 * (1.0 - 1e-4 / r.max(1e-3)).clamp(-1.0, 1.0).acos())).ceil() as usize).clamp(1, 20_000);
    let at = |k: usize| {
        let a = a0 + sweep * k as f64 / n as f64;
        p(c.x + r * a.cos(), c.y + r * a.sin())
    };
    (0..n).map(|k| (at(k), if k + 1 == n { to } else { at(k + 1) })).collect()
}

#[derive(Default)]
struct Tally {
    /// The cases of a flat end mill, a bull nose and a ball-shaped disc.
    kinds: [usize; 3],
    planned: [usize; 3],
    refused: std::collections::BTreeMap<String, usize>,
    gouges: usize,
    uncleared: usize,
    untruthful: usize,
    unnamed: usize,
}

/// The words of a refusal with its numbers taken out, as its name.
fn name_of(text: &str) -> String {
    let t: String = text.chars().map(|c| if c.is_ascii_digit() || c == '.' || c == '-' { '#' } else { c }).collect();
    t.split("#").filter(|s| !s.is_empty()).collect::<Vec<_>>().join("#").chars().take(150).collect()
}

fn feeds(pts: &[Point2], closed: bool, z: f64) -> Vec<Move> {
    let mut b = PathBuilder::new(Point3::new(pts[0].x, pts[0].y, z));
    for q in pts.iter().skip(1).chain(closed.then_some(&pts[0])) {
        b.push(MoveKind::Feed, Point3::new(q.x, q.y, z), Some(500.0));
    }
    b.finish().moves
}

/// The roughing at `z`: the mitred ring at the tool radius and the leave off
/// the walls, an arc of that radius round each wall corner that the ring
/// turns round (its chords off the corner by no less than the radius, as a
/// round offset that the lattice of `Region::offset` would bring nearer by
/// its arc tolerance), and offset rings inside it one tool radius apart.
fn roughing(ring: &[Point2], walls: &Region, inside: bool, r: f64, leave: f64, z: f64) -> Vec<Move> {
    let (sign, d) = (if inside { -1.0 } else { 1.0 }, r + leave);
    let mut moves = Vec::new();
    for l in walls.offset_mitre(sign * d, 1e3).expect("mitre").loops() {
        moves.extend(feeds(l.points(), true, z));
    }
    let n = ring.len();
    for i in 0..n {
        let (a, v, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        // A counter-clockwise ring: a right turn is a corner that the inside ring turns round.
        if (cross(a, v, b) < 0.0) != inside {
            continue;
        }
        let normal = |e: Point2, f: Point2| {
            let l = (f.x - e.x).hypot(f.y - e.y);
            let k = if inside { 1.0 } else { -1.0 };
            (-(f.y - e.y) / l * k, (f.x - e.x) / l * k)
        };
        let (n0, n1) = (normal(a, v), normal(v, b));
        let (t0, mut t1) = (n0.1.atan2(n0.0), n1.1.atan2(n1.0));
        while (t1 - t0).abs() > std::f64::consts::PI {
            t1 += if t1 < t0 { std::f64::consts::TAU } else { -std::f64::consts::TAU };
        }
        let steps = ((t1 - t0).abs() / 1f64.to_radians()).ceil().max(1.0);
        let out = d / (0.5 * (t1 - t0).abs() / steps).cos();
        let mut pts = vec![p(v.x + d * n0.0, v.y + d * n0.1)];
        pts.extend((0..steps as usize).map(|k| t0 + (t1 - t0) * (k as f64 + 0.5) / steps).map(|t| p(v.x + out * t.cos(), v.y + out * t.sin())));
        pts.push(p(v.x + d * n1.0, v.y + d * n1.1));
        moves.extend(feeds(&pts, false, z));
    }
    for k in 1..if inside { 40 } else { 4 } {
        let Ok(off) = walls.offset(sign * (d + k as f64 * r)) else { break };
        if off.is_empty() {
            break;
        }
        for l in off.loops() {
            moves.extend(feeds(l.points(), true, z));
        }
    }
    moves
}

/// One random case, judged into `t`.
fn case(g: &mut Rng, t: &mut Tally) {
    let ring = ring(g);
    let walls = Region::new(vec![Loop::new(ring.clone()).expect("loop")]).expect("walls");
    let r = [2.0, 3.0, 4.0][g.pick(3)];
    let corner = match g.pick(3) {
        0 => 0.0,
        1 => r * g.range(0.1, 0.8),
        _ => r,
    };
    let inside = g.next() < 0.7;
    let leave = g.range(0.05, 0.4);
    let entry = [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix][g.pick(3)];
    let helix_radius = r * g.range(0.3, 1.0);
    let lead = match g.pick(3) {
        0 => Lead::Arc { radius: r * g.range(0.4, 1.0) },
        1 => Lead::Perpendicular { length: r * g.range(0.4, 1.2) },
        _ => Lead::Tangential { radius: r * g.range(0.4, 1.0) },
    };
    let bottom = -g.range(2.0, 8.0);
    let cp = ContourParams {
        tool_diameter: 2.0 * r,
        side: if inside { Side::Inside } else { Side::Outside },
        entry,
        helix_radius,
        lead,
        bottom_z: bottom,
        stepdown: g.range(2.0, 5.0),
        ..super::params()
    };
    let passes = [WallPass { moves: roughing(&ring, &walls, inside, r, leave, bottom), leave }];
    let (lo, hi) = walls.bounds().expect("bounds");
    let m = r + leave + 4.0 * r + 2.0;
    let stock = Region::new(vec![Loop::new(vec![p(lo.x - m, lo.y - m), p(hi.x + m, lo.y - m), p(hi.x + m, hi.y + m), p(lo.x - m, hi.y + m)]).expect("loop")]).expect("stock");
    let job = ContourJob { walls: &walls, stock: (!inside).then_some(&stock), passes: &passes, corner };
    // The helix is wider than the flat bottom: `HELIX_CORE` names that, for a
    // Helix entry and for the helix that a Ramp or a Plunge falls back to
    // (the kernel lists it among the tries refused); only a Helix entry
    // must then be refused.
    let wide = helix_radius > r - corner + 1e-9;
    let core = entry == Entry3D::Helix && wide;
    let kind = if corner == 0.0 { 0 } else if corner < r { 1 } else { 2 };
    t.kinds[kind] += 1;
    match contour_v2(&cp, job) {
        Err(e) => {
            let text = e.to_string();
            let named = text.strip_prefix("invalid machining parameters: ").unwrap_or(&text);
            if !(named.starts_with("V2 contour") && named.ends_with("(turn DEBUGGING V2 PATHS off for the old planner)")) {
                t.unnamed += 1;
                eprintln!("unnamed: {text}");
            }
            let flat = (corner > 0.0).then(|| contour_v2(&cp, ContourJob { corner: 0.0, ..job }).err().map(|e| e.to_string()));
            let truthful = if text.contains(HELIX_CORE) { wide } else { flat.as_ref().is_none_or(|f| f.as_deref() == Some(text.as_str())) };
            if !truthful {
                t.untruthful += 1;
                eprintln!("untruthful (helix {helix_radius:.3}, r {r}, corner {corner:.3}; flat: {flat:?}): {text}");
            }
            *t.refused.entry(name_of(named)).or_default() += 1;
        }
        Ok(path) => {
            t.planned[kind] += 1;
            if core {
                t.untruthful += 1;
                eprintln!("a helix wider than the flat bottom planned (helix {helix_radius:.3}, r {r}, corner {corner:.3})");
            }
            judge(&path, &cp, &ring, &walls, inside, t);
        }
    }
}

/// The gouge and the reach of one planned path.
fn judge(path: &Toolpath, cp: &ContourParams, ring: &[Point2], walls: &Region, inside: bool, t: &mut Tally) {
    let r = cp.tool_diameter * 0.5;
    let to_wall = |a: Point2, b: Point2| edges(ring).map(|(c, d)| seg_seg(a, b, c, d)).fold(f64::INFINITY, f64::min);
    let mut gouged = false;
    for m in &path.moves {
        let low = m.from.z.min(m.to.z);
        if low < cp.bottom_z - 1e-9 {
            gouged = true;
            eprintln!("below the floor: {m:?}");
        }
        let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        if m.kind == MoveKind::Rapid {
            if across && low < cp.top_z - 1e-9 {
                gouged = true;
                eprintln!("a rapid across in the material: {m:?}");
            }
            continue;
        }
        if low >= cp.top_z - 1e-9 {
            continue;
        }
        for (a, b) in chords(m) {
            let d = to_wall(a, b);
            if d < r - GOUGE_TOL - 1e-4 || walls.contains(a) != inside {
                gouged = true;
                eprintln!("gouge {d:.4} < {r} ({}): {m:?}", if inside { "inside" } else { "outside" });
                break;
            }
        }
    }
    t.gouges += usize::from(gouged);
    // Reach: each wall point whose tangent disc of radius r on the cut side
    // stays off the walls must be within r of the lap at each level.
    let sign = if inside == Loop::new(ring.to_vec()).expect("loop").is_ccw() { 1.0 } else { -1.0 };
    let mut missed = 0;
    for z in cp.levels().expect("levels") {
        let lap: Vec<(Point2, Point2)> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9).flat_map(chords).collect();
        for (a, b) in edges(ring) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
            let n = (len / 0.25).ceil() as usize;
            for k in 1..n {
                let s = len * k as f64 / n as f64;
                let w = p(a.x + ux * s, a.y + uy * s);
                // The left normal points inside a counter-clockwise ring.
                let c = p(w.x - sign * uy * r, w.y + sign * ux * r);
                let free = edges(ring).map(|(e, f)| seg_point(c, e, f)).fold(f64::INFINITY, f64::min) >= r - 1e-6 && walls.contains(c) == inside;
                if !free {
                    continue;
                }
                let near = lap.iter().map(|&(e, f)| seg_point(w, e, f)).fold(f64::INFINITY, f64::min);
                if near > r + REACH_TOL {
                    missed += 1;
                    if missed <= 3 {
                        eprintln!("uncleared at {w:?} Z{z:.3}: {near:.4} > {r}");
                    }
                }
            }
        }
    }
    t.uncleared += usize::from(missed > 0);
}

#[test]
fn probe_8185_random_tool_kinds_neither_gouge_nor_leave_rest_and_each_refusal_is_named() {
    let cases: usize = std::env::var("CAMCRAFT_PROBE_CASES").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
    let seed: u64 = std::env::var("CAMCRAFT_PROBE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(8185);
    let mut g = Rng(seed);
    let mut t = Tally::default();
    for _ in 0..cases {
        case(&mut g, &mut t);
    }
    eprintln!("probe 8185: {cases} cases (flat, bull, ball {:?}), planned {:?}, {} gouges, {} uncleared, {} untruthful, {} unnamed", t.kinds, t.planned, t.gouges, t.uncleared, t.untruthful, t.unnamed);
    for (name, n) in &t.refused {
        eprintln!("  refused {n}: {name}");
    }
    assert_eq!((t.gouges, t.uncleared, t.untruthful, t.unnamed), (0, 0, 0, 0), "the oracle");
}
