//! #1531: the rest of a straight, upright flat end mill or bull-nose
//! Waterline - law (f)'s second half for those cutters, read after
//! `finish::bullnose_gouge` found no gouge. Our own design (sphere
//! tracing against exact swept sections, bisection on the solid index);
//! no vendor source.
//!
//! The model is sampled on every facet inside the band the levels cut,
//! from the lowest level to one stepdown over the highest. A sample the
//! cutter could touch only with its tip below the lowest level is left
//! to whatever cuts below the operation's Bottom. Each other sample `p`
//! with outward normal `n` is read twice:
//!
//! - **rest** `r`: how far along `n` from `p` the nearest cutting move's
//!   swept cutter stands ([`Cuts::ray`]). Each straight move's sweep is
//!   exact: a level move sweeps the cutter's section along it, a plunge
//!   stretches the flutes, any other move is posed every quarter of the
//!   tolerance. A sample no cut comes within one tool radius plus one
//!   stepdown of is no claim of this operation - a floor or a top
//!   between the levels, left to another operation, as the ball law
//!   leaves untouched columns. A ray that leaves the band through its
//!   top ends there: above the highest level, the next level's floor a
//!   stepdown up bounds the step as it does between two levels, so a
//!   slope over the highest level (a convex fillet into a top) reads as a
//!   step mark, not as stock the levels missed.
//! - **form limit** `f`, only where `r` is over the tolerance: how far
//!   along `n` the cutter must stand when it is posed to touch `p` and
//!   may enter the model by no more than the gouge allowance
//!   ([`form_limit`]).
//!
//! Verdicts, against the operation's tolerance `tol`:
//! - `r <= tol`: clean.
//! - `r <= f + tol`: the cutter cannot form the model there (a corner
//!   tighter than it): [`Warning::RestUnformed`], the worst `r`. It holds
//!   the post until the maintainers rule on #1531's question.
//! - else `r <= stepdown + rc + tol` (`rc` the corner radius): the step
//!   marks the stated stepdown leaves - between two levels a stepdown
//!   apart, a corner of radius `rc` stands at most `stepdown + rc` off
//!   near-flat ground: [`Warning::Scallop`], advisory. With `rc` at or
//!   over the stepdown, a single missing level fits this bound too, and
//!   so does a missing highest level on a slope (a wall still shows it).
//! - else stock the cutter could reach and the levels left:
//!   [`Warning::Envelope`] rest, which holds the post.
//! - A downward sample above the lowest Z (flat bottom skipped: no cut
//!   under it), or over [`MAX_SAMPLES`]: [`Warning::RestUnjudged`], held.
//!
//! The rest is measured against this operation's own cuts only, on the
//! mesh the operation read (the planner's mesh limit applies).

use super::probe::{Atom, Cutter, Frame};
use super::solid_index::SolidIndex;
use super::types::{VerifyContext, Warning};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

/// More samples than this are not judged: the verdict says so.
pub(super) const MAX_SAMPLES: usize = 2_000_000;

/// The cutter's section: radius, corner radius, flute length.
#[derive(Clone, Copy)]
struct Section {
    r: f64,
    rc: f64,
    len: f64,
}

impl Section {
    /// Distance from a point `rho` off the axis and `h` over the tip to
    /// the section, its flutes `len` tall (0 inside).
    fn dist(&self, rho: f64, h: f64, len: f64) -> f64 {
        let core = self.r - self.rc;
        if h > len {
            return if rho <= self.r { h - len } else { (rho - self.r).hypot(h - len) };
        }
        if h >= self.rc {
            return (rho - self.r).max(0.0);
        }
        if rho <= core {
            return (-h).max(0.0);
        }
        ((rho - core).hypot(h - self.rc) - self.rc).max(0.0)
    }
}

fn xy_seg(q: Point3, a: Point3, b: Point3) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

/// The cutting moves in a bounding-volume tree, searched nearest first.
struct Cuts<'p> {
    moves: Vec<(usize, &'p Move)>,
    sec: Section,
    step: f64,
    nodes: Vec<Node>,
    order: Vec<u32>,
    stack: Vec<u32>,
}

/// A box of moves' end points: a leaf holds `order[a..b]`, an inner node
/// its two children `a` and `b`.
struct Node {
    lo: [f64; 3],
    hi: [f64; 3],
    a: u32,
    b: u32,
    leaf: bool,
}

/// Moves in one leaf, at most.
const LEAF: usize = 8;

fn build(moves: &[(usize, &Move)], order: &mut [u32], base: u32, nodes: &mut Vec<Node>) -> u32 {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for &k in order.iter() {
        let m = moves[k as usize].1;
        for p in [m.from, m.to] {
            for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
            }
        }
    }
    let id = nodes.len() as u32;
    nodes.push(Node { lo, hi, a: base, b: base + order.len() as u32, leaf: true });
    if order.len() > LEAF {
        let ax = usize::from(hi[1] - lo[1] > hi[0] - lo[0]);
        let key = |k: &u32| {
            let m = moves[*k as usize].1;
            if ax == 0 { m.from.x + m.to.x } else { m.from.y + m.to.y }
        };
        let mid = order.len() / 2;
        order.select_nth_unstable_by(mid, |a, b| key(a).total_cmp(&key(b)));
        let (l, r) = order.split_at_mut(mid);
        let a = build(moves, l, base, nodes);
        let b = build(moves, r, base + mid as u32, nodes);
        nodes[id as usize] = Node { lo, hi, a, b, leaf: false };
    }
    id
}

impl<'p> Cuts<'p> {
    fn new(path: &'p Toolpath, sec: Section, step: f64) -> Self {
        let moves: Vec<(usize, &Move)> =
            path.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid).collect();
        let mut order: Vec<u32> = (0..moves.len() as u32).collect();
        let mut nodes = Vec::new();
        if !moves.is_empty() {
            build(&moves, &mut order, 0, &mut nodes);
        }
        Cuts { moves, sec, step, nodes, order, stack: Vec::new() }
    }

    /// A lower bound on the distance from `q` to the sweep of every move
    /// in `nd`: the cutter stands within its radius of its axis in XY, and
    /// between its tip and the top of its flutes in Z.
    fn bound(&self, nd: &Node, q: Point3) -> f64 {
        let dx = (nd.lo[0] - q.x).max(q.x - nd.hi[0]).max(0.0);
        let dy = (nd.lo[1] - q.y).max(q.y - nd.hi[1]).max(0.0);
        (dx.hypot(dy) - self.sec.r).max(nd.lo[2] - q.z).max(q.z - nd.hi[2] - self.sec.len).max(0.0)
    }

    /// Distance from `q` to the sweep of move `m`.
    fn swept(&self, m: &Move, q: Point3) -> f64 {
        let (a, b) = (m.from, m.to);
        if (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 {
            let z0 = a.z.min(b.z);
            return self.sec.dist((q.x - a.x).hypot(q.y - a.y), q.z - z0, self.sec.len + (a.z - b.z).abs());
        }
        if (a.z - b.z).abs() < 1e-9 {
            return self.sec.dist(xy_seg(q, a, b), q.z - a.z, self.sec.len);
        }
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
        let n = ((len / self.step).ceil() as usize).max(1);
        (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                let (x, y, z) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
                self.sec.dist((q.x - x).hypot(q.y - y), q.z - z, self.sec.len)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The nearest sweep to `q` when nearer than `d`: (distance, move).
    fn near(&mut self, q: Point3, d: f64) -> Option<(f64, usize)> {
        let mut best: Option<(f64, usize)> = None;
        let mut lim = d;
        let mut stack = std::mem::take(&mut self.stack);
        stack.clear();
        if !self.nodes.is_empty() {
            stack.push(0);
        }
        while let Some(i) = stack.pop() {
            let nd = &self.nodes[i as usize];
            if self.bound(nd, q) >= lim {
                continue;
            }
            if nd.leaf {
                for &k in &self.order[nd.a as usize..nd.b as usize] {
                    let (at, m) = self.moves[k as usize];
                    let s = self.swept(m, q);
                    if s < lim {
                        lim = s;
                        best = Some((s, at));
                    }
                }
            } else {
                let (a, b) = (nd.a, nd.b);
                let (ba, bb) = (self.bound(&self.nodes[a as usize], q), self.bound(&self.nodes[b as usize], q));
                // The nearer child is searched first: it is pushed last.
                if ba <= bb {
                    stack.extend([b, a]);
                } else {
                    stack.extend([a, b]);
                }
            }
        }
        self.stack = stack;
        best
    }

    /// The rest along `n` from `p`: where the ray first meets a sweep,
    /// within `cap`, and the move it meets. A ray that reaches the plane
    /// `z = ceil` first ends there, against the nearest sweep it passed
    /// (else the nearest within `cap` of `p`). `None` past `cap`, or at
    /// the plane with no sweep within `cap`. Every step is more than
    /// `eps`, so the ray ends.
    fn ray(&mut self, p: Point3, n: Point3, cap: f64, eps: f64, ceil: f64) -> Option<(f64, usize)> {
        let reach = 0.5 * self.sec.r.max(4.0 * eps);
        let to_ceil = if n.z > 1e-12 { ((ceil - p.z) / n.z).max(0.0) } else { f64::INFINITY };
        let (mut t, mut passed) = (0.0, None);
        while t <= cap {
            if t >= to_ceil {
                let at = passed.or_else(|| self.near(p, cap).map(|(_, at)| at));
                return at.map(|at| (to_ceil, at));
            }
            let q = Point3::new(p.x + n.x * t, p.y + n.y * t, p.z + n.z * t);
            match self.near(q, reach) {
                Some((d, at)) if d <= eps => return Some((t, at)),
                Some((d, at)) => {
                    passed = Some(at);
                    t += d;
                }
                None => t += reach,
            }
        }
        None
    }
}

/// How far along `n` a cutter posed to touch `p` must stand so that it
/// enters the model by no more than `allow`: 0 when it can touch `p`,
/// `cap` when it cannot come within `cap`. An up-facing sample may be
/// met anywhere on the flat bottom, so twelve directions and three radii
/// are tried at the touch before the cutter is backed off over its centre.
#[allow(clippy::too_many_arguments)] // the pose, its cutter and the solid
fn form_limit(index: &mut SolidIndex, atoms: &[Atom], sec: Section, allow: f64, p: Point3, n: Point3, cap: f64) -> f64 {
    let core = sec.r - sec.rc;
    let nxy = n.x.hypot(n.y);
    let mut gouges = |delta: f64, off: [f64; 2]| {
        let c = Point3::new(p.x + n.x * (sec.rc + delta), p.y + n.y * (sec.rc + delta), p.z + n.z * (sec.rc + delta));
        let (ux, uy) = if nxy > 1e-9 { (n.x / nxy * core, n.y / nxy * core) } else { (off[0], off[1]) };
        let frame = Frame::new(Point3::new(c.x + ux, c.y + uy, c.z - sec.rc), None);
        index.hits(&frame, [0.0; 3], atoms, allow, 0.0, &[], &[], false, &[])
    };
    if nxy <= 1e-9 {
        for k in 0..12 {
            let a = std::f64::consts::TAU * k as f64 / 12.0;
            for f in [0.0, 0.5, 0.999] {
                if !gouges(0.0, [a.cos() * core * f, a.sin() * core * f]) {
                    return 0.0;
                }
            }
        }
    } else if !gouges(0.0, [0.0; 2]) {
        return 0.0;
    }
    if gouges(cap, [0.0; 2]) {
        return cap;
    }
    let (mut lo, mut hi) = (0.0, cap);
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        if gouges(mid, [0.0; 2]) { lo = mid } else { hi = mid }
    }
    hi
}

/// Samples of `t` no farther apart than `h`, with its vertices and edges.
/// Lazy: a large facet never holds its whole grid before the cap is read.
fn samples(t: &Triangle, h: f64) -> impl Iterator<Item = Point3> + '_ {
    let e = |a: Point3, b: Point3| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
    let k = ((e(t.a, t.b).max(e(t.b, t.c)).max(e(t.c, t.a)) / h).ceil() as usize).clamp(1, 4096);
    (0..=k).flat_map(move |i| {
        (0..=(k - i)).map(move |j| {
            let (u, v) = (i as f64 / k as f64, j as f64 / k as f64);
            let w = 1.0 - u - v;
            Point3::new(
                t.a.x * w + t.b.x * u + t.c.x * v,
                t.a.y * w + t.b.y * u + t.c.y * v,
                t.a.z * w + t.b.z * u + t.c.z * v,
            )
        })
    })
}

/// The worst sample of one verdict: (rest, move).
type Worst = Option<(f64, usize)>;

fn keep(w: &mut Worst, r: f64, at: usize) {
    if w.is_none_or(|b| r > b.0) {
        *w = Some((r, at));
    }
}

/// The rest verdicts of an upright flat or bull-nose Waterline cut at
/// `stepdown`, whose cutting moves are straight and gouge-free.
pub(super) fn judge(path: &Toolpath, cx: &VerifyContext, cutter: Cutter, tol: f64, stepdown: f64, first_cut: usize) -> Vec<Warning> {
    let unjudged = vec![Warning::RestUnjudged { at: first_cut, cells: 0, claims: 0 }];
    let Some(facets) = cx.model.filter(|f| !f.is_empty()) else { return unjudged };
    let judged = Cutter::judged(cx.tool, Some(cutter));
    let mut atoms = judged.atoms();
    atoms.retain(|a| a.z0 < judged.flute_len);
    let Some(mut index) = SolidIndex::build(facets) else { return unjudged };
    if atoms.is_empty() || !(stepdown.is_finite() && stepdown > 0.0) {
        return unjudged;
    }
    let sec = Section { r: judged.radius, rc: judged.corner_r, len: judged.flute_len };
    let levels = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| [m.from.z, m.to.z]);
    let (z_lo, z_hi) = levels.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| (a.min(z), b.max(z)));
    if !(z_lo.is_finite() && z_hi.is_finite()) {
        return unjudged;
    }
    let band = (z_lo - 1e-9, path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.from.z == m.to.z)
        .map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max) + stepdown);
    let model_bottom = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::INFINITY, f64::min);
    let h = (0.5 * stepdown).clamp(0.05, 0.25 * sec.r);
    let (cap, eps, allow) = (sec.r + stepdown, 0.05 * tol, cx.tightened(tol));
    let mut cuts = Cuts::new(path, sec, 0.25 * tol);
    let (mut unformed, mut marks, mut missed): (Worst, Worst, Worst) = (None, None, None);
    let mut count = 0usize;
    for t in facets {
        let n = t.normal();
        let bottom = n.z < -1e-6 && [t.a.z, t.b.z, t.c.z].iter().all(|z| (*z - model_bottom).abs() <= 1e-6);
        if n == Point3::ZERO || bottom || [t.a.z, t.b.z, t.c.z].iter().all(|z| *z < band.0 || *z > band.1) {
            continue;
        }
        for p in samples(t, h).filter(|p| p.z >= band.0 && p.z <= band.1) {
            count += 1;
            if count > MAX_SAMPLES || n.z < -1e-6 {
                return unjudged;
            }
            // The tip that touches `p`: below the lowest level, not ours.
            if p.z + sec.rc * (n.z - 1.0) < z_lo - 1e-6 {
                continue;
            }
            let Some((r, at)) = cuts.ray(p, n, cap, eps, band.1) else { continue };
            if r <= tol {
                continue;
            }
            let f = form_limit(&mut index, &atoms, sec, allow, p, n, cap);
            if r <= f + tol {
                keep(&mut unformed, r, at);
            } else if r <= stepdown + sec.rc + tol {
                keep(&mut marks, r, at);
            } else {
                keep(&mut missed, r, at);
            }
        }
    }
    let mut out = Vec::new();
    out.extend(unformed.map(|(mm, at)| Warning::RestUnformed { at, mm }));
    out.extend(missed.map(|(r, at)| Warning::Envelope { at, gouge_mm: 0.0, rest_mm: r, over: None }));
    out.extend(marks.map(|(mm, at)| Warning::Scallop { at, mm, gate_mm: tol }));
    out
}

#[cfg(test)]
mod tests {
    use super::Section;

    /// The section's distance, read off a 6 mm R1 bull-nose and a 6 mm
    /// flat end mill, 10 mm of flute: beside, under, at the corner, over.
    #[test]
    fn the_section_distance_is_the_cutter_shape() {
        let bull = Section { r: 3.0, rc: 1.0, len: 10.0 };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(near(bull.dist(4.0, 5.0, 10.0), 1.0), "beside the flutes");
        assert!(near(bull.dist(1.0, -0.5, 10.0), 0.5), "under the flat core");
        assert!(near(bull.dist(2.0 + 2.0f64.sqrt(), 1.0 - 2.0f64.sqrt(), 10.0), 1.0), "off the corner, 45 degrees");
        assert!(near(bull.dist(2.5, 0.5, 10.0), 0.0), "inside the corner");
        assert!(near(bull.dist(1.0, 12.0, 10.0), 2.0), "over the flutes");
        let flat = Section { r: 3.0, rc: 0.0, len: 10.0 };
        assert!(near(flat.dist(3.0, -1.0, 10.0), 1.0), "under the sharp corner");
        assert!(near(flat.dist(6.0, -4.0, 10.0), 5.0), "off the sharp corner");
    }
}
