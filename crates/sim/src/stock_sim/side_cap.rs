//! Issue #9392: the most that the metal of a side can stand out between two places,
//! from the cuts alone.
//!
//! A cut that comes in against a side leaves nothing past its own floor. So the floor
//! of each such cut is a limit for the metal, whatever else was cut, and the lowest of
//! them holds. [`Caps::cap`] finds that limit for a strip of the side over the full
//! length of the rays. It divides the strip along the rays until the limit is close to
//! what the cuts leave there. No ray is read, so it is fast also where a side was cut in
//! thousands of short or round passes (#9408, review).
//!
//! The limit in one cell: the solid of a straight pass is convex, so its floor over the
//! cell is highest at one of the four corners. For a round pass, one place of the tool
//! stands for all of it: the one nearest to the middle of the cell. Each step can only
//! make the limit higher than the metal, never lower.
//!
//! Provenance: branch and bound (Land and Doig, 1960) with the maximum of a convex
//! function at the corners of a box; the tool profiles are those of `dexel_arc`.

use std::cell::Cell;
use std::sync::Arc;

use super::carry_exact::Frame;
use super::carry_history::History;
use super::carry_profile::Profile;
use super::dexel_arc::ArcSweep;
use super::dexel_bull::corner_floor;
use crate::cl::MoveKind;
use crate::geometry::Point3;

/// The limit is this close to what the cuts leave in the middle of a cell, mm: closer
/// is no gain.
const NEAR: f64 = 1e-7;
/// A strip that comes this close to the end of the blank goes on to the end, mm: the reads
/// stay a little inside it, and a slope is highest there.
const EDGE: f64 = 1e-5;
/// The shortest cell along the rays, mm.
const SHORTEST: f64 = 0.005;
/// The most floors that one strip reads, and one side. After them only the level floors
/// of straight passes give a limit.
const STRIP: usize = 200_000;
const FLOORS: usize = 20_000_000;
/// The part of [`FLOORS`] that the wide strips can read ([`Caps::wide`]).
const WIDE_FLOORS: usize = FLOORS / 4;

/// Moves that are in line to this are one pass, mm: the numbers of one row can differ in the
/// last digit.
const IN_LINE: f64 = 1e-9;

/// The path of the tool in its own plane.
enum Path {
    /// The middle of the tool on one level, from one place to another.
    Level(Point3, Point3),
    /// A straight move that also goes up or down.
    Sloped,
    Round(ArcSweep),
}

/// One cut that comes in against the side.
struct Pass {
    profile: Arc<Profile>,
    frame: Frame,
    path: Path,
    /// What it can reach along the side and along the rays.
    at: (f64, f64),
    ray: (f64, f64),
    /// From the tool's own height to the distance along the outward direction.
    shift: f64,
    /// The furthest in that its tip comes, along the outward direction.
    lowest: f64,
    /// Where the tool stops, for a pass on one level.
    tip: Option<Point3>,
    /// The tool can be this far from `path`, in the plane and in its height.
    slack: f64,
}

/// A part of a strip: its ends along the side and along the rays.
#[derive(Clone, Copy)]
struct Part {
    at: (f64, f64),
    ray: (f64, f64),
}

impl Part {
    fn middle(&self) -> (f64, f64) {
        (0.5 * (self.at.0 + self.at.1), 0.5 * (self.ray.0 + self.ray.1))
    }
}

/// The height of the tool over its tip, `far` from its axis.
pub(super) fn lift(p: &Profile, far: f64) -> f64 {
    let r = p.radius;
    if far > r {
        f64::INFINITY
    } else if let Some(cot) = p.cone {
        cot * far
    } else if p.ball {
        r - (r * r - far * far).max(0.0).sqrt()
    } else {
        p.corner.map_or(0.0, |c| corner_floor(0.0, far, r, c))
    }
}

/// The place on the line from `a` to `b` that is nearest to `x`, `y`, as a part of it.
fn nearest(a: Point3, b: Point3, x: f64, y: f64) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx * dx + dy * dy;
    if long > 0.0 { (((x - a.x) * dx + (y - a.y) * dy) / long).clamp(0.0, 1.0) } else { 0.0 }
}

impl Pass {
    fn of(profile: &Arc<Profile>, frame: Frame, along_x: bool, sign: f64) -> Option<Self> {
        let (m, r) = (&profile.motion, profile.radius);
        let known = m.kind != MoveKind::Rapid && m.is_finite() && r.is_finite() && r >= 0.0;
        if !known || profile.corner.is_some_and(|c| !c.is_finite() || c < 0.0) {
            return None;
        }
        let path = match m.arc {
            // An arc with no sweep is a straight move, as each other reader has it.
            Some(arc) if arc.plane.is_xy() => ArcSweep::of(m, arc).map(Path::Round),
            Some(_) => return None,
            None => None,
        };
        let path = path.unwrap_or_else(|| {
            let deepest = m.from.z.min(m.to.z);
            if m.from.z == m.to.z || m.from.x == m.to.x && m.from.y == m.to.y {
                Path::Level(Point3::new(m.from.x, m.from.y, deepest), Point3::new(m.to.x, m.to.y, deepest))
            } else {
                Path::Sloped
            }
        });
        let (x0, x1, y0, y1) = match &path {
            Path::Round(sweep) => sweep.bbox(),
            _ => (m.from.x.min(m.to.x), m.from.x.max(m.to.x), m.from.y.min(m.to.y), m.from.y.max(m.to.y)),
        };
        let (mut at, mut ray) = ((f64::INFINITY, f64::NEG_INFINITY), (f64::INFINITY, f64::NEG_INFINITY));
        for (x, y) in [(x0, y0), (x0, y1), (x1, y0), (x1, y1)] {
            let p = frame.apply(Point3::new(x, y, 0.0));
            let along = if along_x { p.y } else { p.x };
            at = (at.0.min(along - r), at.1.max(along + r));
            ray = (ray.0.min(p.z - r), ray.1.max(p.z + r));
        }
        let shift = sign * if along_x { frame.t.x } else { frame.t.y };
        let tip = if let Path::Level(_, to) = path { Some(to) } else { None };
        let finite = [at.0, at.1, ray.0, ray.1, shift].iter().all(|v| v.is_finite());
        finite.then(|| Self { profile: profile.clone(), frame, path, at, ray, shift, lowest: m.from.z.min(m.to.z) + shift, tip, slack: 0.0 })
    }

    /// Take `next` into this pass where the same tool goes on along the same axis on the same
    /// level: the two sweeps are one then. A finish is often cut in many such moves. What the
    /// two are not in line goes to `slack`, so the limit is never under the metal.
    fn goes_on(&mut self, next: &Self) -> bool {
        let (Path::Level(a, b), Path::Level(c, d)) = (&self.path, &next.path) else { return false };
        let (a, b, c, d) = (*a, *b, *c, *d);
        let shape = |p: &Self| (p.profile.radius, p.profile.ball, p.profile.corner, p.profile.cone, p.frame.q, p.frame.t);
        let same = |u: f64, v: f64| (u - v).abs() <= IN_LINE;
        let row = |f: fn(&Point3) -> f64| [b, c, d].iter().all(|p| same(f(p), f(&a)));
        let meets = self.tip.is_some_and(|t| same(t.x, c.x) && same(t.y, c.y) && same(t.z, c.z));
        let (on_x, on_y) = (row(|p| p.y), row(|p| p.x));
        if !meets || shape(self) != shape(next) || !row(|p| p.z) || !(on_x || on_y) {
            return false;
        }
        let ends = |f: fn(&Point3) -> f64| (f(&a).min(f(&b)).min(f(&d)), f(&a).max(f(&b)).max(f(&d)));
        self.path = if on_x {
            let (from, to) = ends(|p| p.x);
            Path::Level(Point3 { x: from, ..a }, Point3 { x: to, ..a })
        } else {
            let (from, to) = ends(|p| p.y);
            Path::Level(Point3 { y: from, ..a }, Point3 { y: to, ..a })
        };
        self.slack = 2.0 * IN_LINE;
        self.tip = next.tip;
        self.at = (self.at.0.min(next.at.0), self.at.1.max(next.at.1));
        self.ray = (self.ray.0.min(next.ray.0), self.ray.1.max(next.ray.1));
        self.lowest = self.lowest.min(next.lowest);
        true
    }

    /// Where the tool stands over this place of the side, in its own plane.
    fn own(&self, along_x: bool, at: f64, ray: f64) -> (f64, f64) {
        let p = self.frame.back(if along_x { Point3::new(0.0, at, ray) } else { Point3::new(at, 0.0, ray) });
        (p.x, p.y)
    }

    /// No metal stands further out than this over the part.
    fn over(&self, along_x: bool, part: Part) -> f64 {
        let ((a0, a1), (r0, r1)) = (part.at, part.ray);
        let corners = [(a0, r0), (a0, r1), (a1, r0), (a1, r1)].map(|(a, r)| self.own(along_x, a, r));
        let highest = |f: &dyn Fn(f64, f64) -> f64| corners.iter().map(|c| f(c.0, c.1)).fold(f64::NEG_INFINITY, f64::max);
        // The tool at one place of its path.
        let stands = |p: Point3| p.z + highest(&|x, y| lift(&self.profile, (x - p.x).hypot(y - p.y)));
        let m = &self.profile.motion;
        let middle = || {
            let (a, r) = part.middle();
            self.own(along_x, a, r)
        };
        let own = match &self.path {
            Path::Level(a, b) => {
                let far = highest(&|x, y| {
                    let t = nearest(*a, *b, x, y);
                    (x - a.x - (b.x - a.x) * t).hypot(y - a.y - (b.y - a.y) * t)
                });
                a.z + self.slack + lift(&self.profile, far + self.slack)
            }
            // The record of a cone has a sharp tip, and `Profile::floor` can have a flat one.
            Path::Sloped if self.profile.cone.is_some() => {
                let (x, y) = middle();
                let t = nearest(m.from, m.to, x, y);
                stands(Point3::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t, m.from.z + (m.to.z - m.from.z) * t))
            }
            Path::Sloped => highest(&|x, y| self.profile.floor(x, y)),
            Path::Round(sweep) => {
                let (x, y) = middle();
                stands(sweep.nearest(x, y))
            }
        };
        if own.is_nan() { f64::INFINITY } else { own + self.shift }
    }
}

/// The level floor of one cut: how far out it is, and what it covers along the side
/// and along the rays.
struct Floor {
    out: f64,
    at: (f64, f64),
    ray: (f64, f64),
}

/// The limits that the cuts of a body give to one side.
pub(super) struct Caps {
    along_x: bool,
    passes: Vec<Pass>,
    /// The level floors of the straight passes, the furthest in first.
    floors: Vec<Floor>,
    /// The two ends of the blank along the side and along the rays.
    ends: (f64, f64),
    ray: (f64, f64),
    /// The floors that were read.
    read: Cell<usize>,
}

impl Caps {
    pub(super) fn new(h: &History, along_x: bool, sign: f64, ends: (f64, f64), ray: (f64, f64)) -> Self {
        let out = usize::from(!along_x);
        let order = |a: f64, b: f64| (a.min(b), a.max(b));
        let mut floors: Vec<Floor> = h.cuts.iter().filter_map(|c| c.floor_rect(out, sign)).map(|(a, b)| {
            let ((ao, aa), (_, ba)) = if along_x { ((a.x, a.y), (b.x, b.y)) } else { ((a.y, a.x), (b.y, b.x)) };
            Floor { out: ao * sign, at: order(aa, ba), ray: order(a.z, b.z) }
        }).collect();
        floors.sort_by(|a, b| a.out.total_cmp(&b.out));
        let mut passes: Vec<Pass> = Vec::new();
        let mut last: Option<&Arc<Profile>> = None;
        for cut in h.cuts.iter().filter(|c| c.open_to(out, sign)) {
            // An arc has one cut for each of its pieces, and all have the whole arc here.
            if last.is_some_and(|p| Arc::ptr_eq(p, &cut.profile)) {
                continue;
            }
            last = Some(&cut.profile);
            let Some(pass) = Pass::of(&cut.profile, cut.frame, along_x, sign) else { continue };
            if !passes.last_mut().is_some_and(|before| before.goes_on(&pass)) {
                passes.push(pass);
            }
        }
        Self { along_x, passes, floors, ends, ray, read: Cell::new(0) }
    }

    /// How many floors were read.
    pub(super) fn read(&self) -> usize {
        self.read.get()
    }

    /// How far out metal can stand between the two places at the most. A limit under
    /// `enough` is not made closer.
    pub(super) fn cap(&self, at: (f64, f64), enough: f64) -> f64 {
        let at = self.to_ends(at);
        let level = self.level(at);
        if level <= enough || self.read.get() >= FLOORS { level } else { level.min(self.divided(at, enough, false)) }
    }

    /// The limit of a strip many cells wide, where it is not more than `enough`; infinite in
    /// each other case. The ridges between passes along the side are the same at each place.
    pub(super) fn wide(&self, at: (f64, f64), enough: f64) -> f64 {
        let at = self.to_ends(at);
        let level = self.level(at);
        if level <= enough || self.read.get() >= WIDE_FLOORS { level } else { self.divided(at, enough, true) }
    }

    fn to_ends(&self, (from, to): (f64, f64)) -> (f64, f64) {
        (if from - self.ends.0 < EDGE { self.ends.0 } else { from }, if self.ends.1 - to < EDGE { self.ends.1 } else { to })
    }

    /// The limit from the level floors that cover the strip over the full length of the
    /// rays.
    fn level(&self, (from, to): (f64, f64)) -> f64 {
        let over: Vec<&Floor> = self.floors.iter().filter(|f| f.at.0 <= from && f.at.1 >= to).collect();
        let covers = |n: usize| {
            let mut rays: Vec<(f64, f64)> = over[..n].iter().map(|f| f.ray).collect();
            rays.sort_by(|a, b| a.0.total_cmp(&b.0));
            let end = rays.iter().fold(self.ray.0, |end, r| if r.0 <= end { end.max(r.1) } else { end });
            end >= self.ray.1
        };
        if over.is_empty() || !covers(over.len()) {
            return f64::INFINITY;
        }
        let (mut short, mut full) = (0, over.len());
        while full - short > 1 {
            let mid = usize::midpoint(short, full);
            if covers(mid) { full = mid } else { short = mid }
        }
        over[full - 1].out
    }

    /// The limit from all passes, cell by cell along the rays. `wide`: see [`Caps::wide`].
    fn divided(&self, at: (f64, f64), enough: f64, wide: bool) -> f64 {
        let first: Vec<&Pass> = self.passes.iter().filter(|p| p.at.0 <= at.0 && p.at.1 >= at.1).collect();
        let shortest = if wide { SHORTEST } else { (0.5 * (at.1 - at.0)).max(SHORTEST) };
        let limit = if wide { WIDE_FLOORS } else { STRIP };
        let (mut most, mut read) = (f64::NEG_INFINITY, 0);
        let mut open = vec![(self.ray, first)];
        while let Some((ray, near)) = open.pop() {
            let part = Part { at, ray };
            let middle = part.middle();
            let point = Part { at: (middle.0, middle.0), ray: (middle.1, middle.1) };
            let (mut cap, mut real) = (f64::INFINITY, f64::INFINITY);
            for pass in &near {
                if pass.lowest < cap && pass.ray.0 <= ray.0 && pass.ray.1 >= ray.1 {
                    read += 1;
                    cap = cap.min(pass.over(self.along_x, part));
                    if cap <= enough.max(most) {
                        break;
                    }
                }
            }
            if cap <= enough.max(most) {
                most = most.max(cap);
                continue;
            }
            for pass in &near {
                if pass.lowest < real && pass.ray.0 <= middle.1 && pass.ray.1 >= middle.1 {
                    read += 1;
                    real = real.min(pass.over(self.along_x, point));
                }
            }
            // Nothing cut the middle: no smaller cell gives a limit there. A wide strip is of no
            // use where the cuts leave more than `enough`.
            if real == f64::INFINITY || read >= limit || wide && real > enough {
                most = f64::INFINITY;
                break;
            }
            // Or no number stands between the two ends: no smaller cell exists.
            if cap - real <= NEAR || ray.1 - ray.0 <= shortest || super::side_reach::middle(ray.0, ray.1).is_none() {
                most = most.max(cap);
                continue;
            }
            for half in [(ray.0, middle.1), (middle.1, ray.1)] {
                open.push((half, near.iter().copied().filter(|p| p.ray.0 <= half.1 && p.ray.1 >= half.0).collect()));
            }
        }
        self.read.set(self.read.get().saturating_add(read));
        most
    }
}
