//! One piece of what a leaning cut clears ([`super`], #9769, #9395): the straight sweep of the flutes at one pose, its outline in plan and its heights on a vertical line. Provenance: our own swept-cylinder / swept-sphere math; no vendor material consulted.

use super::super::midpose::{self, Pose};
use super::super::probe::Cutter;
use super::super::rapid_stack_lean::flutes::Flutes;
use super::super::rapid_stack_lean_sweep::{Reading, swept_ball_span, swept_cyl_span};
use super::super::rapid_stack_lean_turn::{two_ways, unit};
use super::super::types::{Mode, VerifyContext};

use crate::cl::{MAX_ARC_CHORDS, Move};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// What the outline of a piece is grown by in the index, mm: rounding.
const ROUND: f64 = 1e-6;

#[derive(Clone, Copy)]
pub(super) struct CutShape {
    pub(super) r: f64,
    s0: f64,
    s1: f64,
    /// The place of the ball's centre up the axis, and its radius.
    ball: Option<(f64, f64)>,
    /// A tip under `s0` that [`LeaningCuts::tip`] reads.
    tip: bool,
    /// The model excess, for the outline of a piece alone.
    excess: f64,
}

impl CutShape {
    /// `None` for a tool whose cutting shape is not known. The square cylinder that
    /// [`Cutter::judged`] puts in the place of a cutter it can not read is larger
    /// than the real one: safe where steel must not hit, wrong where it clears. A
    /// drawn outline is an outer bound too.
    pub(super) fn from_context(cx: &VerifyContext<'_>) -> Option<(Self, Option<Flutes>)> {
        if cx.mode == Mode::Undercut {
            return None;
        }
        let real = cx.cutter?;
        let c = Cutter::judged(cx.tool, Some(real));
        let cutting = |c: Cutter| Cutter { body: None, neck: None, ..c };
        if cutting(c) != cutting(real) || c.outline.is_some() || c.undercut.is_some() || !c.radius.is_finite() || c.radius <= 0.0 || !c.flute_len.is_finite() || c.flute_len <= 0.0 {
            return None;
        }
        let r = c.radius;
        let is_ball = c.pilot.is_none()
            && c.tip_angle == 0.0
            && (c.corner_r - r).abs() <= 1e-6
            && c.flute_len >= 2.0 * r;
        let tip_h = if is_ball { r } else { c.tip_height() };
        if !tip_h.is_finite() || tip_h < 0.0 {
            return None;
        }
        let s1 = c.flute_len;
        if s1 <= tip_h && !is_ball {
            return None;
        }
        // A pilot is read larger than it is.
        let tip = if is_ball || tip_h == 0.0 || c.pilot.is_some() { None } else { Flutes::of(&c, 0.0) };
        Some((Self { r, s0: tip_h, s1, ball: is_ball.then_some((r, r)), tip: tip.is_some(), excess: cx.model_excess.max(0.0) }, tip))
    }

    /// This cutter without all that is `round` mm or less from its skin. Under the
    /// flutes of a ball there is no skin, so their low end stays. A tip that is no full
    /// ball is read whole or not at all, so a smaller cutter has none (#9395).
    fn less(self, round: f64) -> Self {
        let s0 = if self.ball.is_some() { self.s0 } else { self.s0 + round };
        Self { r: self.r - round, s0, s1: self.s1 - round, ball: self.ball.map(|(up, r)| (up, r - round)), tip: self.tip && round == 0.0, ..self }
    }
}

pub(super) struct Piece {
    pub(super) at: usize,
    pub(super) p0: Point3,
    pub(super) p1: Point3,
    pub(super) a: [f64; 3],
    r: f64,
    s0: f64,
    s1: f64,
    ball: Option<(f64, f64)>,
    /// The whole flutes swept this space, their tip too.
    pub(super) whole: bool,
    /// The most that a reader grows the piece by.
    excess: f64,
    pub(super) min_x: f64,
    pub(super) max_x: f64,
    pub(super) min_y: f64,
    pub(super) max_y: f64,
    min_z: f64,
    max_z: f64,
}

impl Piece {
    fn new(at: usize, p0: Point3, p1: Point3, a: [f64; 3], shape: CutShape, shrink_r: f64, shrink_s: f64) -> Option<Self> {
        let (r, s0, s1) = (shape.r - shrink_r, shape.s0 + shrink_s, shape.s1 - shrink_s);
        let ball = shape.ball.map(|(up, r)| (up, r - shrink_r)).filter(|b| b.1 > 0.0);
        let cyl_ok = r > 0.0 && s1 > s0;
        if !cyl_ok && ball.is_none() {
            return None;
        }
        let (r, s0, s1) = if cyl_ok { (r, s0, s1) } else { (0.0, 0.0, 0.0) };
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_z, mut max_z) = (f64::INFINITY, f64::NEG_INFINITY);
        let whole = shape.tip && shrink_r == 0.0 && shrink_s == 0.0;
        let mut expand = |p: Point3, s: f64, rad: f64| {
            let (cx, cy, cz, rad) = (p.x + s * a[0], p.y + s * a[1], p.z + s * a[2], rad + shape.excess);
            min_x = min_x.min(cx - rad);
            max_x = max_x.max(cx + rad);
            min_y = min_y.min(cy - rad);
            max_y = max_y.max(cy + rad);
            min_z = min_z.min(cz - rad);
            max_z = max_z.max(cz + rad);
        };
        for p in [p0, p1] {
            if cyl_ok {
                expand(p, s0, r);
                expand(p, s1, r);
            }
            if whole {
                expand(p, 0.0, shape.r);
            }
            if let Some((off, br)) = ball {
                expand(p, off, br);
            }
        }
        [min_x, max_x, min_y, max_y, min_z, max_z]
            .iter()
            .all(|v| v.is_finite())
            .then_some(Self { at, p0, p1, a, r, s0, s1, ball, whole, excess: shape.excess, min_x, max_x, min_y, max_y, min_z, max_z })
    }

    /// Whether the box round this piece holds a part of the vertical line `q` in one
    /// of the heights `open`.
    pub(super) fn near(&self, q: Point2, open: &[(f64, f64)]) -> bool {
        q.x >= self.min_x && q.x <= self.max_x && q.y >= self.min_y && q.y <= self.max_y && open.iter().any(|&(lo, hi)| self.min_z < hi && self.max_z > lo)
    }

    /// The X range that this piece can touch at a Y from `y0` to `y1`, never too small.
    /// Its plan outline is the convex hull of its axis points, grown by its radius. So a
    /// point of it is no more than the radius from a point of the hull, and the ends of
    /// that part of the hull are on the lines between two of the axis points.
    pub(super) fn x_range(&self, y0: f64, y1: f64) -> Option<(f64, f64)> {
        let cyl = self.r > 0.0 && self.s1 > self.s0;
        let grow = self.ball.map_or(0.0, |b| b.1).max(if cyl { self.r } else { 0.0 }) + self.excess + ROUND;
        let (lo, hi) = (y0 - grow, y1 + grow);
        let up = [cyl.then_some(self.s0), cyl.then_some(self.s1), self.ball.map(|b| b.0), self.whole.then_some(0.0)];
        let plan = |p: Point3| up.map(|s| s.map(|s| (p.x + s * self.a[0], p.y + s * self.a[1])));
        let ends = [plan(self.p0), plan(self.p1)];
        let points = || ends.iter().flatten().copied().flatten();
        let mut out: Option<(f64, f64)> = None;
        for (i, a) in points().enumerate() {
            for b in points().skip(i) {
                let (a, b) = if a.1 <= b.1 { (a, b) } else { (b, a) };
                if b.1 < lo || a.1 > hi {
                    continue;
                }
                let x = |y: f64| if b.1 > a.1 { a.0 + (b.0 - a.0) * ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0) } else { a.0 };
                for x in [if a.1 < lo { x(lo) } else { a.0 }, if b.1 > hi { x(hi) } else { b.0 }] {
                    out = Some(out.map_or((x, x), |(l, h)| (l.min(x), h.max(x))));
                }
            }
        }
        out.map(|(l, h)| (l - grow, h + grow))
    }

    /// The heights on the vertical line `q` that this piece clears, `grow` wider: its
    /// flutes, its ball.
    pub(super) fn spans(&self, q: Point2, grow: f64, how: Reading) -> [Option<(f64, f64)>; 2] {
        let flutes = (self.r > 0.0 && self.s1 > self.s0).then(|| swept_cyl_span(self.p0, self.p1, self.a, self.s0, self.s1, self.r + grow, q, how)).flatten();
        [flutes, self.ball.and_then(|(off, br)| swept_ball_span(self.p0, self.p1, self.a, off, br + grow, q, how))]
    }
}

/// The pieces that the leaning cut `m`, move `at`, clears together with the `round` mm
/// about them.
pub(super) fn pieces_of(at: usize, m: &Move, (p0, p1): (Pose, Pose), whole: CutShape, round: f64, gouge_tol: f64, out: &mut Vec<Piece>) {
    let shape = whole.less(round);
    let (Some(a0), Some(a1)) = (unit(p0), unit(p1)) else { return };
    let held = midpose::change(p0, p1).is_none();
    if m.arc.is_none() && held {
        out.extend(Piece::new(at, m.from, m.to, a0, shape, 0.0, 0.0));
        return;
    }
    // The tool stands at the two ends, whatever the way between them.
    out.extend(Piece::new(at, m.from, m.from, a0, shape, 0.0, 0.0));
    out.extend(Piece::new(at, m.to, m.to, a1, shape, 0.0, 0.0));
    // The tolerance that `midpose` cuts the chords by.
    let tol = if gouge_tol.is_finite() && gouge_tol > 0.0 { gouge_tol } else { 0.01 };
    if two_ways(a0, a1) || (m.arc.is_some() && m.segments3(tol).len() >= MAX_ARC_CHORDS) {
        return;
    }
    // How far a place of a chord is from the arc. At a held pose the nearest place of
    // the arc counts: the sagitta. In a turn the place of the same pose counts, and that
    // one also slips along the arc: less than 1.24 sagittas on a chord of up to a half
    // circle, and no more than the diameter, 2 `tol`, on a longer one.
    let off = match (m.arc, held) {
        (None, _) => 0.0,
        (Some(_), true) => tol,
        (Some(_), false) => 2.0 * tol,
    };
    let ivs = midpose::even_intervals(m, a0, a1, whole.s1, tol);
    let last = ivs.len().saturating_sub(1);
    for (k, iv) in ivs.iter().enumerate() {
        if !held && k < last {
            out.extend(Piece::new(at, iv.p1, iv.p1, iv.a1, shape, off, off));
        }
        // `swing` bounds each pose of the interval, not its ends alone. A place `s` up
        // the axis goes sideways by `s` swing or less, and along the axis by a radius
        // times swing and a term of the second order. No number gives no piece.
        let shrink_r = off + whole.s1 * iv.swing;
        let shrink_s = off + (whole.r + whole.s0 * iv.swing) * iv.swing;
        out.extend(Piece::new(at, iv.p0, iv.p1, iv.am, shape, shrink_r, shrink_s));
    }
}
