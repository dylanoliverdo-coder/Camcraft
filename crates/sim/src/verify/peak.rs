//! The metal that a round end leaves beside its tip, for the rapid law (d) (#9658).
//!
//! [`super::rest::Rest`] reads each cut as clear down to its tip plane over the whole
//! radius. That is true for a flat end. A ball or a bull nose stands higher toward its rim,
//! so a peak stays between two passes, and a rapid under its top goes through metal.
//!
//! **The one rule.** This read only adds a finding. [`super::rapids`] asks it about a rapid
//! that its own reads pass, so nothing that they hold can pass through it. It names a rapid
//! only for a point where metal is **certain**, and each thing that is not known is a
//! "no" ([`Peaks::of`], [`Peaks::top_at`], [`Peaks::hit`]):
//!
//! | What | Known |
//! |---|---|
//! | The cutter | its tip is stated, and it is a ball or a bull nose: no point, outline, undercut or pilot |
//! | The stock over a point | the outline of a flat-topped stock, or the true round of a declared bar. The part alone is no stock |
//! | What the operations ahead left of it | the lowest column of their grid beside the point ([`Ahead`]) |
//! | The tool on the rapid, and on each earlier cut near it | upright, with no rotary axis |
//! | The height that a cut left at a point | never over the true one: the lowest place of the cutter in reach, less [`SURE`], with the cut one gouge tolerance nearer. A chord of an arc is read as near and as low as the arc can be |
//! | The height of the rapid over a point | a place where its cutter does stand |
//!
//! Metal counts from one gouge tolerance up, and only where an earlier cut of this path
//! reached the point: all other metal is a question for the reads of [`super::rapids`].
//!
//! **The search.** The plan under the rapid is split into squares. A square is dropped when
//! one cut left nothing in it over the lowest that the cutter of the rapid stands there, or
//! where the rapid goes back along a cut ([`Round::retraces`]), or where no stock can stand so
//! high; the point in the middle of each other one is asked. In the smallest square no more is asked,
//! so a peak narrower than about [`MIN_HALF`] can stay without a finding, as it was before.
//! The cuts that make one line are read as that line too ([`lines`]), so the joints between them cost no squares.
//! A rapid that needs too many squares ([`super::rapids_capsule::max_squares`]) is held as one that was not judged.
//!
//! Provenance: plane geometry of the ball and of the corner arc on a straight move; our own design.

use super::cut_index::CutIndex;
use super::laws::dist2_seg;
use super::midpose::Pose;
use super::probe::Cutter;
use super::rapids_capsule::{MIN_HALF, STOP_EVERY, Wall, max_squares, walls_near};
use super::rapids_posed::leaning;
use super::rest::{Cut, Rest};
use super::round_bar::RoundBar;
use super::sliced_stock::outline_is_exact;
use super::types::{Mode, VerifyContext, Warning};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::Columns;

/// What a height of a cut is read lower (mm), more than the error of its search on a usual slope.
const SURE: f64 = 1e-6;
/// The steps of the search for the lowest place: the last one is under a ten-thousandth of the way.
const STEPS: usize = 24;
/// The most cuts that are read as one line: this bounds the time to find them.
const LONGEST: usize = 256;

/// A ball or a bull nose: the flat in its middle and the radius of its corner.
#[derive(Clone, Copy)]
struct Round {
    radius: f64,
    corner: f64,
}

impl Round {
    /// The end of `cutter`, when it is certain. [`Cutter::judged`] has dropped a tip that
    /// does not fit the tool, so a round one here is the stated one.
    fn of(cutter: &Cutter) -> Option<Self> {
        let plain = cutter.tip_angle == 0.0 && cutter.outline.is_none() && cutter.undercut.is_none() && cutter.pilot.is_none();
        let (radius, corner) = (cutter.radius, cutter.corner_r);
        let fits = radius.is_finite() && corner > 0.0 && corner <= radius && corner <= cutter.flute_len;
        (plain && fits).then_some(Self { radius, corner })
    }

    /// How high the end stands over its tip at `rho` from the axis. It never falls, and it
    /// bends up only.
    fn lift(&self, rho: f64) -> f64 {
        let e = (rho - (self.radius - self.corner)).clamp(0.0, self.corner);
        self.corner - (self.corner * self.corner - e * e).max(0.0).sqrt()
    }

    /// The lowest place of the end over `q` on the straight run `s`, as far as the search
    /// finds it: a place where the end does stand. `near` is how much nearer the run can be;
    /// below 0 it is how much farther `q` can be, and the height is then never under the true one.
    fn lowest(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        let (a, d) = (s.0, (s.1.x - s.0.x, s.1.y - s.0.y, s.1.z - s.0.z));
        let far = |t: f64| ((a.x + d.0 * t - q.x).hypot(a.y + d.1 * t - q.y) - near).max(0.0);
        let z = |t: f64| a.z + d.2 * t + self.lift(far(t));
        let len2 = d.0 * d.0 + d.1 * d.1;
        if len2 <= f64::EPSILON {
            // `far` is over the radius where the point can be out of reach.
            return (far(0.0) <= self.radius).then(|| z(0.0).min(z(1.0)));
        }
        let mid = ((q.x - a.x) * d.0 + (q.y - a.y) * d.1) / len2;
        let reach = self.radius + near;
        if reach < 0.0 {
            return None;
        }
        let off = (a.x + d.0 * mid - q.x).hypot(a.y + d.1 * mid - q.y);
        let half = ((reach * reach - off * off) / len2).sqrt(); // NaN out of reach
        let (mut lo, mut hi) = ((mid - half).max(0.0), (mid + half).min(1.0));
        if half.is_nan() || lo > hi {
            return None;
        }
        if d.2 == 0.0 {
            return Some(z(mid.clamp(0.0, 1.0)));
        }
        // The height bends up only along the run, so the thirds close in on the lowest place.
        for _ in 0..STEPS {
            let (u, v) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if z(u) <= z(v) { hi = v } else { lo = u }
        }
        Some(z(lo).min(z(hi)))
    }

    /// Whether the cut `cut` came along the rapid `run` itself, or close beside it, on all of it that can be the
    /// lowest place over a point within `hd` of `q`. Then the same end left nothing there over the rapid and `tol`.
    /// On a level run the nearest place is the lowest one, and it moves by `hd` at most; else each place in reach counts.
    /// The cut is read `near` nearer and `off` higher than its run.
    fn retraces(&self, run: &(Point3, Point3), (cut, near, off): (&(Point3, Point3), f64, f64), q: Point2, (hd, d): (f64, f64), tol: f64) -> bool {
        let (at, len) = nearest(run, q);
        let level = run.0.z == run.1.z || len <= SURE;
        let half = if level { hd } else { d + hd } / len.max(SURE);
        let out = (dist2_seg(q, flat(&run.0), flat(&run.1)).sqrt() + hd).min(d);
        let rho = if level { out } else { d };
        [at - half, at + half].into_iter().all(|t| {
            let on = place(run, t.clamp(0.0, 1.0));
            let low = if len <= SURE { run.0.z.min(run.1.z) } else { on.z };
            let by = place(cut, nearest(cut, flat(&on)).0);
            let aside = ((by.x - on.x).hypot(by.y - on.y) - near).max(0.0);
            rho + aside <= self.radius && by.z + off + self.lift(rho + aside) - self.lift(rho) <= low + tol - SURE
        })
    }
}

/// How far along `s` (0 to 1) the nearest place to `q` is in plan, and the length of `s` there.
fn nearest(s: &(Point3, Point3), q: Point2) -> (f64, f64) {
    let (dx, dy) = (s.1.x - s.0.x, s.1.y - s.0.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > f64::EPSILON { ((q.x - s.0.x) * dx + (q.y - s.0.y) * dy) / len2 } else { 0.0 };
    (t.clamp(0.0, 1.0), len2.sqrt())
}

/// The place at `t` of `s`.
fn place(s: &(Point3, Point3), t: f64) -> Point3 {
    let (d, a) = ((s.1.x - s.0.x, s.1.y - s.0.y, s.1.z - s.0.z), s.0);
    Point3::new(a.x + d.0 * t, a.y + d.1 * t, a.z + d.2 * t)
}

/// One straight piece of a cut, or a line of them.
struct Piece {
    run: (Point3, Point3),
    at: usize,
    /// How much nearer and how much lower (mm) the true arc can be than this chord of it.
    sag: f64,
    upright: bool,
    /// For a line: how far (mm) from `run` its pieces can be. [`Peaks::stands`] reads the pieces and not the line.
    line: Option<f64>,
}

impl Piece {
    /// Whether `next` goes on where this one ends, with no move between them.
    fn goes_on(&self, next: &Self) -> bool {
        let (a, b) = (self.run.1, next.run.0);
        let gap = (a.x - b.x).abs().max((a.y - b.y).abs()).max((a.z - b.z).abs());
        self.upright && next.upright && self.sag == 0.0 && next.sag == 0.0 && next.at == self.at + 1 && gap <= SURE
    }
}

/// Whether `pieces` go one way along one line, with each joint within `off` of it in plan and in height.
/// Coordinates with three decimals are never in line to the last digit.
fn in_line(pieces: &[Piece], off: f64) -> bool {
    let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else { return false };
    let run = (first.run.0, last.run.1);
    let (dx, dy) = (run.1.x - run.0.x, run.1.y - run.0.y);
    pieces.iter().all(|p| {
        let (q, ahead) = (p.run.1, (p.run.1.x - p.run.0.x) * dx + (p.run.1.y - p.run.0.y) * dy);
        let on = place(&run, nearest(&run, flat(&q)).0);
        ahead > 0.0 && (on.x - q.x).hypot(on.y - q.y) <= off && (on.z - q.z).abs() <= off
    })
}

/// The lines that two or more of `pieces` make ([`in_line`]).
fn lines(pieces: &[Piece], off: f64) -> Vec<Piece> {
    let (mut out, mut from) = (Vec::new(), 0);
    for to in 1..=pieces.len() {
        let on = pieces.get(to - 1).zip(pieces.get(to)).is_some_and(|(last, next)| last.goes_on(next));
        if on && to - from < LONGEST && pieces.get(from..=to).is_some_and(|all| in_line(all, off)) {
            continue;
        }
        if let Some([first, .., last]) = pieces.get(from..to) {
            out.push(Piece { run: (first.run.0, last.run.1), at: last.at, sag: 0.0, upright: true, line: Some(off) });
        }
        from = to;
    }
    out
}

/// What the operations ahead left of the raw stock: one height for each cell, read at its centre.
#[derive(Clone, Copy)]
struct Ahead<'p, 'd>(&'p Columns<'d>);

impl Ahead<'_, '_> {
    /// The tops of the cells that come within `reach` of `q`, and of each cell beside them.
    fn tops(&self, q: Point2, reach: f64) -> impl Iterator<Item = f64> + '_ {
        let (cell, o) = (self.0.cell(), self.0.origin());
        // The casts saturate, and a NaN gives 0.
        let first = |v: f64| (((v - reach) / cell).floor() - 1.0).max(0.0) as usize;
        let end = |v: f64, n: usize| (((v + reach) / cell).floor() + 2.0).clamp(0.0, n as f64) as usize;
        let xs = first(q.x - o.x)..end(q.x - o.x, self.0.nx());
        let ys = first(q.y - o.y)..end(q.y - o.y, self.0.ny());
        ys.flat_map(move |iy| xs.clone().map(move |ix| self.0.top_at(ix, iy)))
    }

    /// The height of the stock at `q`: the lowest of the cells there, so that a cut that reached `q` is in it.
    /// A cell with no verdict, or no cell at all, is no metal.
    fn stands_at(&self, q: Point2) -> f64 {
        let low = self.tops(q, 0.0).map(|z| if z.is_nan() { f64::NEG_INFINITY } else { z });
        low.reduce(f64::min).unwrap_or(f64::NEG_INFINITY)
    }

    /// No [`Self::stands_at`] within `hd` of `q` is higher.
    fn highest(&self, q: Point2, hd: f64) -> f64 {
        self.tops(q, hd).fold(f64::NEG_INFINITY, f64::max)
    }
}

/// The cuts of a path whose cutter has a round end.
pub(super) struct Peaks<'r, 'c, 'a> {
    rest: &'r Rest<'c, 'a>,
    end: Round,
    bar: Option<RoundBar>,
    pieces: Vec<Piece>,
    index: CutIndex,
    /// The one top of the raw stock.
    top: f64,
    tol: f64,
}

fn flat(p: &Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

impl<'r, 'c, 'a> Peaks<'r, 'c, 'a> {
    /// `None` where no peak is certain for the whole path (the table above).
    pub(super) fn of(path: &Toolpath, poses: &[(Pose, Pose)], rest: &'r Rest<'c, 'a>, cutter: &Cutter) -> Option<Self> {
        let cx: &VerifyContext = rest.cx();
        let end = Round::of(cutter)?;
        // With no stock the outline is that of the part, and its highest point says nothing of the place beside a boss.
        let facets = cx.stock_facets.filter(|f| !f.is_empty());
        let known = cx.cap_solids.is_empty() && (cx.round_bar.is_some() || facets.map_or(cx.stock.is_some(), outline_is_exact));
        // The context has the higher top of the part and the stock. The stock is not over its own facets.
        let own = facets.filter(|_| cx.round_bar.is_none()).into_iter().flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]).reduce(f64::max);
        let top = own.map_or(cx.stock_top_z, |z| z.min(cx.stock_top_z));
        if cx.mode == Mode::Undercut || !known || !top.is_finite() || path.moves.iter().any(|m| m.rotary.is_some()) {
            return None;
        }
        let tol = if cx.gouge_tol.is_finite() { cx.gouge_tol.max(SURE) } else { return None };
        let mut pieces = Vec::new();
        for (at, m) in path.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid) {
            let upright = poses.get(at).is_some_and(|p| !leaning(*p));
            let sag = if m.arc.is_some() { tol } else { 0.0 };
            pieces.extend(m.segments3(tol).into_iter().map(|run| Piece { run, at, sag, upright, line: None }));
        }
        pieces.extend(lines(&pieces, 0.5 * tol));
        let as_cut = |p: &Piece| -> Cut { (flat(&p.run.0), flat(&p.run.1), p.run.0.z.min(p.run.1.z), p.at) };
        let cuts: Vec<Cut> = pieces.iter().map(as_cut).collect();
        // The index files each piece for the widest reach that is asked of it.
        let index = CutIndex::new(&cuts, end.radius + 2.0 * tol + 1e-9);
        Some(Self { rest, end, bar: cx.round_bar, pieces, index, top, tol })
    }

    /// The top of the stock over `q`, where metal is certain.
    fn top_at(&self, q: Point2, ahead: Option<Ahead>) -> Option<f64> {
        let top = ahead.map_or(self.top, |a| a.stands_at(q).min(self.top));
        match self.bar {
            Some(bar) => bar.top_at(q).map(|z| z.min(top)),
            None => self.rest.in_stock(q).then_some(top),
        }
    }

    /// The highest that stock can stand within `hd` of `q`; `walls` are the edges of its outline there.
    fn top_near(&self, q: Point2, hd: f64, walls: &[Wall], ahead: Option<Ahead>) -> Option<f64> {
        let top = ahead.map_or(self.top, |a| a.highest(q, hd).min(self.top));
        match self.bar {
            Some(bar) => bar.top_near(q, hd).map(|z| z.min(top)),
            None => (!walls.is_empty() || self.rest.in_stock(q)).then_some(top),
        }
    }

    /// Metal stands at `q` over `tip`: a cut of `near` reached the point, and no one took it lower. Each cut is read one
    /// gouge tolerance nearer: the side of a round end is steep, so a rounded point of the path is much more in height.
    fn stands(&self, near: &[usize], q: Point2, tip: f64, ahead: Option<Ahead>) -> bool {
        let Some(top) = self.top_at(q, ahead).filter(|top| *top > tip) else { return false };
        let mut left = f64::INFINITY;
        for p in near.iter().filter_map(|&k| self.pieces.get(k)).filter(|p| p.line.is_none()) {
            if let Some(z) = self.end.lowest(&p.run, q, p.sag + self.tol) {
                left = left.min(z - p.sag - SURE);
                if left <= tip {
                    return false;
                }
            }
        }
        left.is_finite() && left.min(top) > tip
    }

    /// Whether the piece `p` left nothing within `hd` of `q` that [`Self::stands`] finds under the rapid `run`. `floor`
    /// is the lowest that its cutter stands there, and the tolerance.
    fn clears(&self, p: &Piece, run: &(Point3, Point3), q: Point2, (hd, d): (f64, f64), floor: f64) -> bool {
        let off = p.line.unwrap_or(0.0);
        let near = self.tol - off;
        self.end.lowest(&p.run, q, near - hd).is_some_and(|z| z + off <= floor) || self.end.retraces(run, (&p.run, near, off), q, (hd, d), self.tol)
    }

    /// The finding for the rapid `m`, move `i`: it goes through metal that a round end certainly left there, or the
    /// search came to no end. `d` is the radius that the other reads of a rapid give the tool. `left` is what the
    /// operations ahead left of the stock: where there are some and that cannot be read, there is no finding.
    pub(super) fn finding<'p, 'd: 'p>(&self, m: &Move, i: usize, pose: (Pose, Pose), d: f64, left: impl FnOnce() -> Option<&'p Columns<'d>>) -> Option<Warning> {
        // The raw stock is over what is left of it: a rapid that is clear of the one is clear of the other.
        let raw = self.hit(m, i, pose, d, None)?;
        if self.rest.cx().cut_ahead { self.hit(m, i, pose, d, Some(Ahead(left()?))) } else { Some(raw) }
    }

    fn hit(&self, m: &Move, i: usize, pose: (Pose, Pose), d: f64, ahead: Option<Ahead>) -> Option<Warning> {
        let cx = self.rest.cx();
        let ends = [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z];
        if leaning(pose) || !(d.is_finite() && d > 0.0) || ends.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let (run, tol) = ((m.from, m.to), self.tol);
        let (a, b, low) = (flat(&m.from), flat(&m.to), m.from.z.min(m.to.z));
        if low + tol >= self.top {
            return None;
        }
        let near: Vec<usize> = self.index.near_capsule(a, b, d).into_iter().filter(|&k| self.pieces.get(k).is_some_and(|p| p.at < i)).collect();
        let cuts = || near.iter().filter_map(|&k| self.pieces.get(k));
        let highest = cuts().map(|p| p.run.0.z.max(p.run.1.z)).fold(f64::NEG_INFINITY, f64::max) + self.end.corner;
        if low + tol >= highest || cuts().any(|p| !p.upright) {
            return None;
        }
        let half = 0.5 * (a.x - b.x).abs().max((a.y - b.y).abs()) + d;
        let limit = max_squares((b.x - a.x).hypot(b.y - a.y));
        let min_half = cx.gouge_tol.max(MIN_HALF).min(d * 0.25);
        let edges = cx.stock.unwrap_or(cx.region).loops().iter().flat_map(|l| l.points().iter().copied().zip(l.points().iter().copied().cycle().skip(1)));
        let walls: Vec<Wall> = if self.bar.is_some() { Vec::new() } else { edges.collect() };
        let mut squares = 0_usize;
        let mut stack = vec![(Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)), half, near, walls)];
        while let Some((q, half, near, walls)) = stack.pop() {
            if squares.is_multiple_of(STOP_EVERY) && crate::stop::requested() {
                return None; // the caller reads the stop: no verdict
            }
            squares += 1;
            if squares > limit {
                return Some(Warning::RapidNotJudged { at: i });
            }
            let hd = half * std::f64::consts::SQRT_2;
            let rho = dist2_seg(q, a, b).sqrt();
            if rho > d + hd {
                continue;
            }
            // The lowest that the cutter of the rapid stands over any point of the square.
            let Some(floor) = self.end.lowest(&run, q, hd).map(|z| z + tol - SURE) else { continue };
            let walls = walls_near(&walls, q, hd);
            if self.top_near(q, hd, &walls, ahead).is_none_or(|top| top <= floor) {
                continue;
            }
            if near.iter().filter_map(|&k| self.pieces.get(k)).any(|p| self.clears(p, &run, q, (hd, d), floor)) {
                continue;
            }
            if rho <= d && self.end.lowest(&run, q, 0.0).is_some_and(|z| self.stands(&near, q, z + tol, ahead)) {
                return Some(Warning::RapidInStock { at: i });
            }
            if half <= min_half {
                continue;
            }
            let half = 0.5 * half;
            let reach = self.end.radius + 2.0 * tol + half * std::f64::consts::SQRT_2;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let c = Point2::new(q.x + sx * half, q.y + sy * half);
                let in_reach = |k: &usize| self.pieces.get(*k).is_some_and(|p| dist2_seg(c, flat(&p.run.0), flat(&p.run.1)) <= reach * reach);
                let near: Vec<usize> = near.iter().copied().filter(in_reach).collect();
                if !near.is_empty() {
                    stack.push((c, half, near, walls.clone()));
                }
            }
        }
        None
    }
}
