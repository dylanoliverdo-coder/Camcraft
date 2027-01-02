//! The round walls of a model about the axis of a tapped hole, each read as one cylinder (#10189). Our own geometry: a round hole in a mesh is a prism whose sides are chords of its circle, so the corners between two sides stand on the circle and each other point of a side stands on its chord. The circle through the corners is a linear least squares fit from elementary geometry; no vendor source.
//!
//! The mesh of a side does not matter: the facets of one plane are put
//! together first, so a point on a chord (a split side, or the edge of a
//! pocket) is never read as a corner. The axis is read from the corners too,
//! because a record can stand a little off the axis of the model.
//!
//! A steep cone (a hole with draft) and a wall of leaning triangles have their
//! level edges on circles too. Such a facet is read by its level edge, and a
//! cone by the edges of its narrow end. Bands that make one straight cone are
//! one hole with one narrow end.

use super::hole_wall::WALL_SAG;
use super::swept::seg_dist;
use super::tap_wall::{WALL_NZ, WALL_TOL};
use crate::geometry::Triangle;

/// How far the axis of the model may stand from the record's, mm. A centre
/// that is rounded to 0.001 inch is off by 0.018 mm at most.
pub(super) const AXIS_OFF: f64 = 0.05;

/// How far a point may stand off a line and be on it, mm: four times the
/// rounding of a file with three decimals.
const ON_LINE: f64 = 0.003;

/// Two axes nearer than this are one, mm.
const SAME_AXIS: f64 = 0.001;

/// How far two facets of one side may turn against each other, radians.
const SAME_TURN: f64 = 0.02;

/// How far a corner may stand off the fitted circle, mm.
pub(super) const FIT_TOL: f64 = 0.003;

/// A facet that leans in or out by more than this over its own height is read
/// by its level edge, mm: over the rounding of a file with three decimals.
const LEAN: f64 = 0.002;

/// Two heights nearer than this are one, mm.
const SAME_Z: f64 = 1e-4;

/// A side shorter than this share of its chord (a rest beside a pocket) has no
/// sure line.
const WHOLE: f64 = 0.3;

/// A chord nearer to the axis than this share of its corners' radius is not
/// a side of a round hole (a hexagon's is 0.866).
const LEAST_SIDE: f64 = 0.86;

/// The part of the circle that the sides of a cylinder must cover, degrees.
const LEAST_COVER: usize = 45;

type P2 = [f64; 2];

fn dot(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn minus(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

/// A vertical facet in plan, about the record's axis.
struct Flat {
    /// The unit normal, turned away from the axis, and its angle.
    n: P2,
    turn: f64,
    p: [P2; 3],
    z: [f64; 2],
    lean: Option<Lean>,
}

/// The rest of a facet that is read by its level edge: the height of that
/// edge, and the corner at the other height.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lean {
    edge_z: f64,
    tip_z: f64,
    tip: P2,
}

impl Lean {
    fn meets(&self, o: &Self) -> bool {
        (self.edge_z - o.edge_z).abs() <= SAME_Z && (self.tip_z - o.tip_z).abs() <= SAME_Z
    }
}

/// One side of a hole: its two ends in plan and its span in Z.
#[derive(Clone, Copy, Debug)]
pub(super) struct Side {
    pub a: P2,
    pub b: P2,
    pub z: [f64; 2],
    /// How far its farther end stands from the axis of its ring, mm.
    pub r: f64,
    lean: Option<Lean>,
}

/// One round wall of the model: its axis in the plan of the facets, its
/// radius, and its sides.
#[derive(Clone, Debug)]
pub(super) struct Ring {
    pub c: P2,
    pub r: f64,
    /// The part of the circle that has a side, degrees.
    pub cover: usize,
    pub chords: Vec<Side>,
}

fn flat(f: &Triangle, xy: P2) -> Option<Flat> {
    let n = (f.b - f.a).cross(f.c - f.a);
    let (len, flat) = (n.dot(n).sqrt(), n.x.hypot(n.y));
    if len.is_nan() || len <= 1e-12 || n.z.abs() > WALL_NZ * len {
        return None;
    }
    let p = [[f.a.x, f.a.y], [f.b.x, f.b.y], [f.c.x, f.c.y]].map(|p| minus(p, xy));
    let z = [f.a.z.min(f.b.z).min(f.c.z), f.a.z.max(f.b.z).max(f.c.z)];
    let out = |n: P2, p: P2| if dot(n, p) < 0.0 { [-n[0], -n[1]] } else { n };
    let lean = (z[1] - z[0]) * n.z.abs() / flat;
    if lean > LEAN {
        let h = [f.a.z, f.b.z, f.c.z];
        let level = [(0, 1, 2), (1, 2, 0), (2, 0, 1)].into_iter().find(|&(i, j, _)| (h[i] - h[j]).abs() <= SAME_Z);
        if let Some((i, j, k)) = level {
            let e = minus(p[j], p[i]);
            let len = e[0].hypot(e[1]);
            if len <= 1e-9 {
                return None;
            }
            let n = out([e[1] / len, -e[0] / len], p[i]);
            let lean = Some(Lean { edge_z: h[i], tip_z: h[k], tip: p[k] });
            return Some(Flat { n, turn: n[1].atan2(n[0]), p: [p[i], p[j], p[j]], z, lean });
        }
    }
    // A piece of a cone with no level edge names nothing.
    if lean > WALL_TOL {
        return None;
    }
    let n = out([n.x / flat, n.y / flat], p[0]);
    Some(Flat { n, turn: n[1].atan2(n[0]), p, z, lean: None })
}

fn overlap(a: [f64; 2], b: [f64; 2]) -> bool {
    a[1].min(b[1]) - a[0].max(b[0]) > 1e-6
}

/// The facets of `walls` in one plane that touch, as one side each. Two
/// holes that meet at a step do not share a height, so their sides stay two.
fn sides(mut walls: Vec<Flat>) -> Vec<Side> {
    walls.sort_by(|a, b| a.turn.total_cmp(&b.turn));
    let n = walls.len();
    let mut taken = vec![false; n];
    let mut out = Vec::new();
    for s in 0..n {
        if taken[s] {
            continue;
        }
        taken[s] = true;
        let seed = &walls[s];
        let along = [-seed.n[1], seed.n[0]];
        let d = dot(seed.n, seed.p[0]);
        let mut z = seed.z;
        let mut lean = seed.lean;
        let mut ends = [seed.p[0], seed.p[0]];
        let widen = |ends: &mut [P2; 2], p: &[P2; 3]| {
            for &q in p {
                if dot(q, along) < dot(ends[0], along) {
                    ends[0] = q;
                }
                if dot(q, along) > dot(ends[1], along) {
                    ends[1] = q;
                }
            }
        };
        widen(&mut ends, &seed.p);
        // The facets that turn as the seed does stand next to it in the list,
        // which goes round.
        let mut near: Vec<usize> = Vec::new();
        for step in [1, n - 1] {
            let mut k = (s + step) % n;
            while k != s {
                let turn = (walls[k].turn - seed.turn).abs();
                if turn.min(std::f64::consts::TAU - turn) > SAME_TURN {
                    break;
                }
                near.push(k);
                k = (k + step) % n;
            }
        }
        near.sort_unstable();
        near.dedup();
        let one = |w: &Flat| match (&seed.lean, &w.lean) {
            (None, None) => true,
            (Some(a), Some(b)) => a.meets(b),
            _ => false,
        };
        near.retain(|&k| !taken[k] && one(&walls[k]) && walls[k].p.iter().all(|&q| (dot(seed.n, q) - d).abs() <= ON_LINE));
        loop {
            let before = near.len();
            near.retain(|&k| {
                let w = &walls[k];
                let t = w.p.map(|q| dot(q, along));
                let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                let touch = lo <= dot(ends[1], along) + ON_LINE && hi >= dot(ends[0], along) - ON_LINE;
                if !(touch && overlap(z, w.z)) {
                    return true;
                }
                taken[k] = true;
                widen(&mut ends, &w.p);
                z = [z[0].min(w.z[0]), z[1].max(w.z[1])];
                // The farthest corner over a split edge is the one on the circle.
                if let (Some(l), Some(o)) = (&mut lean, &w.lean)
                    && dot(o.tip, o.tip) > dot(l.tip, l.tip)
                {
                    l.tip = o.tip;
                }
                false
            });
            if near.len() == before {
                break;
            }
        }
        out.push(Side { a: ends[0], b: ends[1], z, r: 0.0, lean });
    }
    out
}

/// Whether the side can be a chord of a round hole about the record's axis.
fn is_chord(s: &Side) -> bool {
    let e = minus(s.b, s.a);
    let len = e[0].hypot(e[1]);
    let far = s.a[0].hypot(s.a[1]).max(s.b[0].hypot(s.b[1]));
    len > 1e-6 && (s.a[0] * e[1] - s.a[1] * e[0]).abs() / len >= LEAST_SIDE * far
}

fn root(of: &mut [usize], mut k: usize) -> usize {
    while of[k] != k {
        of[k] = of[of[k]];
        k = of[k];
    }
    k
}

/// The sides that meet at a corner, group by group, and the corners of each.
fn linked(sides: &[Side]) -> (Vec<usize>, Vec<Vec<P2>>) {
    let mut ends: Vec<(f64, usize, P2)> = sides.iter().enumerate().flat_map(|(k, s)| [(s.a[0], k, s.a), (s.b[0], k, s.b)]).collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut of: Vec<usize> = (0..sides.len()).collect();
    let mut met: Vec<(usize, P2)> = Vec::new();
    for (i, &(x, k, p)) in ends.iter().enumerate() {
        for &(x2, j, q) in ends[i + 1..].iter().take_while(|e| e.0 - x <= ON_LINE) {
            debug_assert!(x2 >= x);
            // Two level edges meet at one height only: the bands of a slight draft
            // stand a few microns apart.
            let level = match (&sides[k].lean, &sides[j].lean) {
                (Some(a), Some(b)) => (a.edge_z - b.edge_z).abs() <= SAME_Z,
                _ => true,
            };
            if j != k && level && (p[1] - q[1]).abs() <= ON_LINE && overlap(sides[k].z, sides[j].z) {
                let (a, b) = (root(&mut of, k), root(&mut of, j));
                of[a] = b;
                met.extend([(k, p), (j, q)]);
            }
        }
    }
    let group: Vec<usize> = (0..sides.len()).map(|k| root(&mut of, k)).collect();
    let mut corners = vec![Vec::new(); sides.len()];
    for (k, p) in met {
        corners[group[k]].push(p);
    }
    (group, corners)
}

/// The centre of the circle through `pts`, by linear least squares. `None`
/// for points that name no circle.
fn centre(pts: &[P2]) -> Option<P2> {
    let count = pts.len() as f64;
    let sum = pts.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    let mid = [sum[0] / count, sum[1] / count];
    let (mut xx, mut xy, mut yy, mut xw, mut yw) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for p in pts {
        let [u, v] = minus(*p, mid);
        let w = u * u + v * v;
        (xx, xy, yy, xw, yw) = (xx + u * u, xy + u * v, yy + v * v, xw + u * w, yw + v * w);
    }
    let det = xx * yy - xy * xy;
    if det.is_nan() || det <= 1e-9 * (xx + yy) * (xx + yy) {
        return None;
    }
    let c = [mid[0] + (xw * yy - yw * xy) / (2.0 * det), mid[1] + (yw * xx - xw * xy) / (2.0 * det)];
    c.iter().all(|v| v.is_finite()).then_some(c)
}

fn spread(pts: &[P2], c: P2) -> (f64, Vec<f64>) {
    let r: Vec<f64> = pts.iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).collect();
    (median(r.clone()), r)
}

pub(super) fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// The axis that a group of corners stands round. Up to two of five corners
/// may be strange (a cut edge); more, and the group names no axis.
fn axis_of(corners: &[P2]) -> Option<P2> {
    let mut pts = corners.to_vec();
    while pts.len() >= 3 && pts.len() * 5 >= corners.len() * 3 {
        let c = centre(&pts)?;
        let (r, each) = spread(&pts, c);
        let worst = each.iter().map(|v| (v - r).abs()).fold(0.0, f64::max);
        if worst <= FIT_TOL {
            return (c[0].hypot(c[1]) <= AXIS_OFF).then_some(c);
        }
        let mut keep = each.iter().map(|v| (v - r).abs() <= (worst * 0.5).max(FIT_TOL));
        pts.retain(|_| keep.next().unwrap_or(false));
    }
    None
}

/// The degrees of the circle about `c` that `sides` cover.
pub(super) fn cover(sides: &[&Side], c: P2) -> usize {
    let mut seen = [false; 360];
    let deg = |p: P2| (p[1] - c[1]).atan2(p[0] - c[0]).to_degrees().rem_euclid(360.0);
    for s in sides {
        let (a, b) = (deg(s.a), deg(s.b));
        let (from, turn) = if (b - a).rem_euclid(360.0) <= 180.0 { (a, (b - a).rem_euclid(360.0)) } else { (b, (a - b).rem_euclid(360.0)) };
        let last = (from + turn) as usize;
        for k in from as usize..=last {
            seen[k % 360] = true;
        }
    }
    seen.iter().filter(|s| **s).count()
}

impl Side {
    /// The unit normal of the line of the side, away from `c`, and how far the
    /// line stands from `c`.
    pub(super) fn line(&self, c: P2) -> (P2, f64) {
        let e = minus(self.b, self.a);
        let len = e[0].hypot(e[1]).max(1e-12);
        let n = [e[1] / len, -e[0] / len];
        let d = dot(n, minus(self.a, c));
        if d < 0.0 { ([-n[0], -n[1]], -d) } else { (n, d) }
    }

    /// Whether the side is long enough to have a sure line.
    pub(super) fn is_whole(&self, c: P2) -> bool {
        let (e, d) = (minus(self.b, self.a), self.line(c).1);
        e[0].hypot(e[1]) >= WHOLE * 2.0 * (self.r * self.r - d * d).max(0.0).sqrt()
    }

    /// How far the side stands inside the circle of its own corners. A rest of a
    /// side is read where the mesh has it.
    pub(super) fn sag(&self, c: P2) -> f64 {
        self.r - if self.is_whole(c) { self.line(c).1 } else { seg_dist(c, self.a, self.b) }
    }
}

/// One band of a cone about an axis: its narrow end and its wide end.
struct Band {
    edge_z: f64,
    tip_z: f64,
    r: f64,
    wide: f64,
    of: Vec<usize>,
}

/// Join the bands of each straight cone about `c`: the sides of its narrow end
/// stay, over the height of the whole cone, and those of the bands before it go.
/// The wide edge of a cone goes too: it is the narrow one of no hole.
fn join_cones(on: &mut Vec<Side>, c: P2) {
    let far = |p: P2| (p[0] - c[0]).hypot(p[1] - c[1]);
    on.retain(|s| s.lean.is_none_or(|l| far(l.tip) >= s.r - FIT_TOL));
    let mut bands: Vec<Band> = Vec::new();
    for (k, s) in on.iter().enumerate() {
        let Some(l) = s.lean.filter(|l| far(l.tip) > s.r + FIT_TOL) else { continue };
        let wide = far(l.tip);
        let same = |b: &&mut Band| (b.edge_z - l.edge_z).abs() <= SAME_Z && (b.tip_z - l.tip_z).abs() <= SAME_Z && (b.r - s.r).abs() <= FIT_TOL;
        if let Some(b) = bands.iter_mut().find(same) {
            b.wide = b.wide.max(wide);
            b.of.push(k);
        } else {
            bands.push(Band { edge_z: l.edge_z, tip_z: l.tip_z, r: s.r, wide, of: vec![k] });
        }
    }
    // The narrow end of each cone is first.
    let way = |b: &Band| (b.tip_z - b.edge_z).signum();
    bands.sort_by(|a, b| (a.edge_z * way(a)).total_cmp(&(b.edge_z * way(b))));
    let mut gone = vec![false; on.len()];
    let mut taken = vec![false; bands.len()];
    for i in 0..bands.len() {
        if taken[i] {
            continue;
        }
        let (z0, r0) = (bands[i].edge_z, bands[i].r);
        let (mut end, mut wide) = (bands[i].tip_z, bands[i].wide);
        let mut joints: Vec<[f64; 2]> = Vec::new();
        loop {
            let next = (0..bands.len()).find(|&j| {
                let b = &bands[j];
                let straight = |q: &[f64; 2]| (r0 + (b.wide - r0) * (q[0] - z0) / (b.tip_z - z0) - q[1]).abs() <= FIT_TOL;
                !taken[j] && j != i && way(b) == way(&bands[i]) && (b.edge_z - end).abs() <= SAME_Z && (b.r - wide).abs() <= FIT_TOL
                    && joints.iter().chain([&[end, wide]]).all(straight)
            });
            let Some(j) = next else { break };
            taken[j] = true;
            joints.push([end, wide]);
            (end, wide) = (bands[j].tip_z, bands[j].wide);
            for &k in &bands[j].of {
                gone[k] = true;
            }
        }
        for &k in &bands[i].of {
            on[k].z = [z0.min(end), z0.max(end)];
        }
    }
    let mut keep = gone.iter().map(|g| !g);
    on.retain(|_| keep.next().unwrap_or(true));
}

/// Each round wall that the facets of `walls` draw about the axis `xy`, or
/// within [`AXIS_OFF`] of it. `reach` is the widest radius of use.
pub(super) fn rings<'a>(walls: impl Iterator<Item = &'a Triangle>, xy: P2, reach: f64) -> Vec<Ring> {
    let near = walls.filter_map(|f| flat(f, xy)).filter(|f| f.p.iter().any(|p| p[0].hypot(p[1]) <= reach + WALL_SAG + AXIS_OFF));
    let all: Vec<Side> = sides(near.collect()).into_iter().filter(is_chord).collect();
    let (group, corners) = linked(&all);
    // The record's own axis is first, and an axis next to one is that one.
    let mut axes: Vec<P2> = vec![[0.0, 0.0]];
    let read: Vec<Option<usize>> = corners
        .iter()
        .map(|p| {
            let c = axis_of(p)?;
            let same = |a: &P2| (a[0] - c[0]).hypot(a[1] - c[1]) <= SAME_AXIS;
            Some(axes.iter().position(same).unwrap_or_else(|| {
                axes.push(c);
                axes.len() - 1
            }))
        })
        .collect();
    let mut out = Vec::new();
    for (k, &c) in axes.iter().enumerate() {
        // A side with an axis of its own is not read about a different one.
        let far = |p: P2| (p[0] - c[0]).hypot(p[1] - c[1]);
        let mut on: Vec<Side> = all
            .iter()
            .zip(&group)
            .filter(|(_, g)| read[**g].is_none_or(|a| a == k))
            .map(|(s, _)| Side { r: far(s.a).max(far(s.b)), ..*s })
            .collect();
        join_cones(&mut on, c);
        on.sort_by(|a, b| b.r.total_cmp(&a.r));
        let mut from = 0;
        while from < on.len() {
            let to = from + on[from..].iter().take_while(|s| on[from].r - s.r <= WALL_TOL).count();
            let members: Vec<&Side> = on[from..to].iter().collect();
            let covered = if members.len() < 3 { 0 } else { cover(&members, c) };
            if covered < LEAST_COVER {
                from += 1; // no round wall has this one as its widest side
                continue;
            }
            let r = median(on[from..to].iter().map(|s| s.r).collect());
            let back = |p: P2| [p[0] + xy[0], p[1] + xy[1]];
            let chords = on[from..to].iter().map(|s| Side { a: back(s.a), b: back(s.b), ..*s }).collect();
            out.push(Ring { c: back(c), r, cover: covered, chords });
            from = to;
        }
    }
    out
}
