//! The upright walls that cuts leave, seen along their own axis, and where two of them
//! cross or stand close together: the plane geometry of `side_feature` (#9670).
//!
//! Provenance: elementary 2D line/circle geometry over `History` cuts.

use super::carry_cut::Cut;
use super::carry_exact::Frame;
use super::carry_history::History;
use super::carry_profile::Profile;
use super::dexel_arc::ArcSweep;
use super::side_cap::lift;
use crate::geometry::Point3;

const EPS: f64 = 1e-9;
/// A rib that is not wider than this is the rounding of two walls on one line, mm.
const RIB: f64 = 0.002;

#[derive(Clone, Copy)]
pub(super) enum Bound2d {
    Seg { ax: f64, ay: f64, dx: f64, dy: f64, len: f64 },
    Circle { cx: f64, cy: f64, rad: f64, sweep: Option<(f64, f64, f64)> },
}

impl Bound2d {
    /// `[x0, x1, y0, y1]`; for an arc the box of its whole circle.
    pub(super) fn bbox(self) -> [f64; 4] {
        match self {
            Self::Seg { ax, ay, dx, dy, len } => {
                let (bx, by) = (ax + dx * len, ay + dy * len);
                [ax.min(bx), ax.max(bx), ay.min(by), ay.max(by)]
            }
            Self::Circle { cx, cy, rad, .. } => [cx - rad, cx + rad, cy - rad, cy + rad],
        }
    }

    /// How far a place is from the wall; for an arc, from its whole circle.
    pub(super) fn distance(self, x: f64, y: f64) -> f64 {
        match self {
            Self::Seg { ax, ay, dx, dy, len } => {
                let t = ((x - ax) * dx + (y - ay) * dy).clamp(0.0, len);
                (x - ax - dx * t).hypot(y - ay - dy * t)
            }
            Self::Circle { cx, cy, rad, .. } => ((x - cx).hypot(y - cy) - rad).abs(),
        }
    }
}

/// One upright wall of a cut.
#[derive(Clone, Copy)]
pub(super) struct Wall {
    /// The number of its cut. Moves in one line are one cut here.
    pub(super) cut: usize,
    pub(super) bound: Bound2d,
    /// The wall is upright from here up. Under it, the cut leaves metal between two of its
    /// walls that is wider than the cell.
    pub(super) edge: f64,
    /// The side that the metal is on, for a straight wall.
    out: (f64, f64),
}

impl Wall {
    /// The same for two walls in one place.
    pub(super) fn key(&self) -> [i64; 7] {
        let n = |v: f64| (v * 1e6).round() as i64;
        match self.bound {
            Bound2d::Seg { ax, ay, dx, dy, len } => [0, n(ax), n(ay), n(ax + dx * len), n(ay + dy * len), n(self.out.0), n(self.out.1)],
            Bound2d::Circle { cx, cy, rad, sweep } => {
                let (a, dir, span) = sweep.unwrap_or((0.0, 0.0, 0.0));
                [1, n(cx), n(cy), n(rad), n(a), n(dir), n(span)]
            }
        }
    }
}

pub(super) fn same_frame(a: Frame, b: Frame) -> bool {
    a.t == b.t && !(0..3).any(|r| (0..3).any(|c| (a.q[r][c] - b.q[r][c]).abs() > 1e-6))
}

/// Straight moves of one tool on one level that go on in one line.
struct Run<'a> {
    cut: usize,
    profile: &'a Profile,
    from: Point3,
    to: Point3,
}

impl<'a> Run<'a> {
    /// Take the move into the run where it goes on.
    fn goes_on(&mut self, next: &Profile) -> bool {
        let m = &next.motion;
        let shape = |p: &Profile| (p.radius, p.ball, p.corner, p.cone);
        let (dx1, dy1) = (self.to.x - self.from.x, self.to.y - self.from.y);
        let (dx2, dy2) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let (len1, len2) = (dx1.hypot(dy1), dx2.hypot(dy2));
        let level = m.from.z == m.to.z && self.from.z == self.to.z && self.to.z == m.from.z;
        let meets = (self.to.x - m.from.x).abs() < 1e-6 && (self.to.y - m.from.y).abs() < 1e-6;
        let ahead = len1 > EPS && len2 > EPS && (dx1 * dy2 - dy1 * dx2).abs() <= EPS * len1 * len2 && dx1 * dx2 + dy1 * dy2 > 0.0;
        let on = level && meets && ahead && shape(self.profile) == shape(next);
        if on {
            self.to = m.to;
        }
        on
    }

    fn walls(&self, gap: f64, out: &mut Vec<Wall>) {
        let (a, b, r) = (self.from, self.to, self.profile.radius);
        let edge = edge_of(self.profile, gap);
        let len = (b.x - a.x).hypot(b.y - a.y);
        if len > EPS {
            let (dx, dy) = ((b.x - a.x) / len, (b.y - a.y) / len);
            for s in [1.0, -1.0] {
                let side = (-dy * s, dx * s);
                let bound = Bound2d::Seg { ax: a.x + side.0 * r, ay: a.y + side.1 * r, dx, dy, len };
                out.push(Wall { cut: self.cut, bound, edge, out: side });
            }
        }
        for p in [a, b] {
            out.extend(circle((p.x, p.y), r, None).map(|bound| Wall { cut: self.cut, bound, edge, out: (0.0, 0.0) }));
        }
    }
}

/// Where the wall of a cut starts: half of `gap` in from its full width.
fn edge_of(p: &Profile, gap: f64) -> f64 {
    p.motion.from.z.min(p.motion.to.z) + lift(p, (p.radius - 0.5 * gap).max(0.0))
}

fn circle((cx, cy): (f64, f64), rad: f64, sweep: Option<&ArcSweep>) -> Option<Bound2d> {
    (rad.is_finite() && rad > EPS).then(|| Bound2d::Circle { cx, cy, rad, sweep: sweep.map(|s| (s.a0, s.dir, s.span)) })
}

/// The walls of all cuts, each in the frame of its own tool.
pub(super) fn walls_of(cuts: &[Cut], gap: f64) -> Vec<Wall> {
    let mut out = Vec::new();
    let mut run: Option<Run<'_>> = None;
    for (cut, c) in cuts.iter().enumerate() {
        let (p, m) = (&*c.profile, &c.profile.motion);
        if !m.is_finite() || !p.radius.is_finite() || p.radius <= EPS {
            continue;
        }
        if let Some(sw) = m.arc.filter(|a| a.plane.is_xy()).and_then(|a| ArcSweep::of(m, a)) {
            let edge = edge_of(p, gap);
            let round = [circle((sw.ox, sw.oy), sw.rad + p.radius, Some(&sw)), circle((sw.ox, sw.oy), sw.rad - p.radius, Some(&sw))];
            let ends = [sw.from, sw.to].map(|e| circle((e.x, e.y), p.radius, None));
            out.extend(round.into_iter().chain(ends).flatten().map(|bound| Wall { cut, bound, edge, out: (0.0, 0.0) }));
            continue;
        }
        if run.as_mut().is_some_and(|r| r.goes_on(p)) {
            continue;
        }
        if let Some(done) = run.replace(Run { cut, profile: p, from: m.from, to: m.to }) {
            done.walls(gap, &mut out);
        }
    }
    if let Some(done) = run {
        done.walls(gap, &mut out);
    }
    out
}

/// The upright sides of the blank of `h`, in the frame of `h`, as walls of no cut: metal
/// between one of them and a wall of a cut is a skin of the blank (#9887). The metal is on
/// the inner side of each. A side that leans in this frame is no wall, and a round blank
/// has none.
pub(super) fn blank_walls(h: &History) -> Vec<Wall> {
    let mut out = Vec::new();
    if h.cylinder.is_some() || h.laid.is_some() {
        return out;
    }
    let (lo, hi, q) = ([h.lo.x, h.lo.y, h.lo.z], [h.hi.x, h.hi.y, h.hi.z], h.frame.q);
    for i in 0..3 {
        let n = (q[0][i], q[1][i]);
        if q[2][i].abs() > 1e-6 || (n.0.hypot(n.1) - 1.0).abs() > 1e-6 {
            continue;
        }
        let (dx, dy) = (-n.1, n.0);
        for (at, inward) in [(lo[i], 1.0), (hi[i], -1.0)] {
            let corners = (0..4).map(|k| {
                let mut p = [0.0; 3];
                p[i] = at;
                let (j, l) = ((i + 1) % 3, (i + 2) % 3);
                (p[j], p[l]) = (if k & 1 == 0 { lo[j] } else { hi[j] }, if k & 2 == 0 { lo[l] } else { hi[l] });
                h.frame.apply(Point3::new(p[0], p[1], p[2]))
            });
            let (mut first, mut last, mut bottom) = (None::<(f64, Point3)>, f64::NEG_INFINITY, f64::INFINITY);
            for c in corners {
                let t = c.x * dx + c.y * dy;
                if first.is_none_or(|f| t < f.0) {
                    first = Some((t, c));
                }
                (last, bottom) = (last.max(t), bottom.min(c.z));
            }
            let Some((t0, a)) = first else { continue };
            let bound = Bound2d::Seg { ax: a.x, ay: a.y, dx, dy, len: last - t0 };
            if last - t0 > EPS && bottom.is_finite() {
                out.push(Wall { cut: usize::MAX, bound, edge: bottom, out: (inward * n.0, inward * n.1) });
            }
        }
    }
    out
}

fn in_sweep((cx, cy): (f64, f64), sweep: Option<(f64, f64, f64)>, (x, y): (f64, f64)) -> bool {
    let Some((a0, dir, span)) = sweep else { return true };
    let angle = (dir * ((y - cy).atan2(x - cx) - a0)).rem_euclid(std::f64::consts::TAU);
    angle <= span + 1e-4 || angle >= std::f64::consts::TAU - 1e-4
}

/// A place in the plane, and `true` where it is the middle of a rib and no crossing.
pub(super) type Place = ((f64, f64), bool);

/// Where the two walls cross in the cell `[x0, x1, y0, y1]`, and the middle of the rib
/// between two straight ones where they are less than `gap` apart.
pub(super) fn crossings(a: &Wall, b: &Wall, gap: f64, cell: [f64; 4], out: &mut Vec<Place>) {
    rib(a, b, gap, cell, out);
    let mut cross = |x: f64, y: f64| {
        if x >= cell[0] && x < cell[1] && y >= cell[2] && y < cell[3] {
            out.push(((x, y), false));
        }
    };
    match (a.bound, b.bound) {
        (Bound2d::Seg { ax, ay, dx, dy, len }, Bound2d::Seg { ax: bx, ay: by, dx: ex, dy: ey, len: other }) => {
            let det = dx * ey - dy * ex;
            // On one line or parallel: no crossing. What stands between them is a rib.
            if det.abs() <= 1e-6 {
                return;
            }
            let (rx, ry) = (bx - ax, by - ay);
            let (t, u) = ((rx * ey - ry * ex) / det, (rx * dy - ry * dx) / det);
            if t >= -1e-4 && t <= len + 1e-4 && u >= -1e-4 && u <= other + 1e-4 {
                cross(ax + t * dx, ay + t * dy);
            }
        }
        (Bound2d::Seg { ax, ay, dx, dy, len }, Bound2d::Circle { cx, cy, rad, sweep }) | (Bound2d::Circle { cx, cy, rad, sweep }, Bound2d::Seg { ax, ay, dx, dy, len }) => {
            let (fx, fy) = (ax - cx, ay - cy);
            let along = fx * dx + fy * dy;
            let disc = along * along - (fx * fx + fy * fy - rad * rad);
            if disc < -1e-9 {
                return;
            }
            let root = disc.max(0.0).sqrt();
            for t in [-along - root, -along + root] {
                let (x, y) = (ax + t * dx, ay + t * dy);
                if t >= -1e-4 && t <= len + 1e-4 && in_sweep((cx, cy), sweep, (x, y)) {
                    cross(x, y);
                }
            }
        }
        (Bound2d::Circle { cx, cy, rad, sweep }, Bound2d::Circle { cx: dx, cy: dy, rad: other, sweep: second }) => {
            let d = (dx - cx).hypot(dy - cy);
            if d < EPS || d > rad + other + 1e-4 || d < (rad - other).abs() - 1e-4 {
                return;
            }
            let along = (rad * rad - other * other + d * d) / (2.0 * d);
            let h = (rad * rad - along * along).max(0.0).sqrt();
            let (ex, ey) = ((dx - cx) / d, (dy - cy) / d);
            for s in [-1.0, 1.0] {
                let (x, y) = (cx + along * ex - s * h * ey, cy + along * ey + s * h * ex);
                if in_sweep((cx, cy), sweep, (x, y)) && in_sweep((dx, dy), second, (x, y)) {
                    cross(x, y);
                }
            }
        }
    }
}

/// The middle line of the rib between two walls that look at each other: a place in each
/// half `gap` of it in the cell. Each column that the rib crosses after a turn gets one
/// (#9887): with places further apart, the metal between two of them was in no column.
///
/// The walls need not be parallel (#10215). The width of the rib is a straight line over
/// the place along `a`, so the part of it that is thinner than `gap` has two ends, at each
/// angle. Where the walls also cross, that part starts at their crossing.
fn rib(a: &Wall, b: &Wall, gap: f64, cell: [f64; 4], out: &mut Vec<Place>) {
    let (Bound2d::Seg { ax, ay, dx, dy, len }, Bound2d::Seg { ax: bx, ay: by, dx: ex, dy: ey, len: other }) = (a.bound, b.bound) else {
        return;
    };
    // Over 60 degrees between them, the metal is as wide as a cell in less than one cell.
    if a.out.0 * b.out.0 + a.out.1 * b.out.1 > -0.5 {
        return;
    }
    let (rx, ry) = (bx - ax, by - ay);
    // Not zero: the walls are less than 60 degrees from parallel.
    let along = dx * ex + dy * ey;
    let first = rx * dx + ry * dy;
    let last = first + other * along;
    // The rib is `wide + lean * t` wide at the place `t` along `a`.
    let lean = (ex * a.out.0 + ey * a.out.1) / along;
    let wide = rx * a.out.0 + ry * a.out.1 - first * lean;
    let (x, y) = (ax + 0.5 * wide * a.out.0, ay + 0.5 * wide * a.out.1);
    let (dx, dy) = (dx + 0.5 * lean * a.out.0, dy + 0.5 * lean * a.out.1);
    let (mut from, mut to) = (first.min(last).max(0.0), first.max(last).min(len));
    for (at, d, lo, hi) in [(wide, lean, RIB, gap), (x, dx, cell[0], cell[1]), (y, dy, cell[2], cell[3])] {
        if d.abs() < EPS {
            if at < lo || at >= hi {
                return;
            }
        } else {
            let (u, v) = ((lo - at) / d, (hi - at) / d);
            (from, to) = (from.max(u.min(v)), to.min(u.max(v)));
        }
    }
    if to > from {
        let n = ((to - from) / (0.5 * gap)).ceil().clamp(1.0, 4e4) as u32;
        out.extend((0..n).map(|i| from + (to - from) * (f64::from(i) + 0.5) / f64::from(n)).map(|t| ((x + t * dx, y + t * dy), true)));
    }
}
