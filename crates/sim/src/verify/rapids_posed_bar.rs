//! The true metal of a lying bar under a POSED rapid (#9421).
//!
//! [`super::rapids_posed`] reads a convicted rapid of a leaning tool again, and it
//! can clear it. It knows the outline and the top of the mesh, and it samples the
//! axis of the tool only. The metal of a declared round that lies ([`RoundBar`])
//! goes past that mesh, and a thin core stands between those samples. So a rapid
//! that the second reading clears is asked here one more time, with the bar itself.
//!
//! The question is that of [`super::rapids_capsule`], less what a leaning tool does
//! not meet: some column of the bar near the rapid has metal over the lowest point of
//! the posed cutter (its low side is under the tip), no cut before the rapid took it,
//! and the posed cutter goes through it. A square of the quadtree is dropped where the
//! cutter, grown by the reach of the square, stays off all metal in it. The bar has an
//! exact height above and below each point, so the air under its side is air here.
//!
//! What an earlier cut of a leaning tool took is gone ([`super::posed_cuts`]): the
//! rest model has the cuts of an upright tool only.
//!
//! Bounded as the capsule is: past its limit of squares the rapid stays convicted.
//!
//! Provenance: our own rest-model geometry; the test of the cutter against a
//! column is that of [`super::swept`] (Minkowski sweep, textbook).

use std::collections::{HashMap, VecDeque};

use super::laws::dist2_seg;
use super::midpose::Pose;
use super::posed_cuts::PosedCuts;
use super::probe::{Atom, Cutter, Frame};
use super::rapids_capsule::{Islands, MIN_HALF, STOP_EVERY, clear_of_island, max_squares};
use super::rapids_posed::Piece;
use super::rest::Rest;
use super::round_bar::RoundBar;
use super::swept::{Body, over_3d, pen_over};
use super::upright::is_upright;

use crate::cl::{MoveKind, Toolpath, normalize_axis};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// A piece of a column that is shorter than this (mm) is read at its middle.
const FINE: f64 = 0.01;
/// Squares larger than this part of the radius of the footprint are read first.
const COARSE: f64 = 0.1;

/// The posed cutter along one rapid: its atoms, and each piece of the way.
struct Swept {
    atoms: Vec<Atom>,
    ways: Vec<(Frame, [f64; 3])>,
    /// A contact not deeper than this is no hit.
    allow: f64,
    pts: Vec<[f64; 2]>,
}

impl Swept {
    /// Whether the cutter goes through the column over `p` from `lo` to `hi`, or,
    /// with a `reach` over 0, can go through one that is nearer to `p` than that.
    fn meets(&mut self, p: Point2, (lo, hi): (f64, f64), reach: f64) -> bool {
        let Self { atoms, ways, allow, pts } = self;
        ways.iter().any(|(fr, d)| {
            let seg = fr.seg(Point3::new(p.x, p.y, lo), Point3::new(p.x, p.y, hi));
            let column = Body::from_edge(&seg, *d);
            if reach > 0.0 {
                return atoms.iter().any(|a| over_3d(&column, a, reach, *allow, pts));
            }
            // The depth of `pen` is the one to the side. Near the pole of a ball that is far more than the true
            // depth. What is deeper than the allowance is still in the cutter when it moves by the allowance to
            // the tip, or half to the tip and half to the side.
            let mut moved = |down: f64, side: f64| {
                let column = Body::from_edge(&seg.map(|[x, y, z]| [x, y, z - down]), *d);
                atoms.iter().any(|a| pen_over(&column, a, 0.0, side, pts) >= side - 1e-9)
            };
            let part = *allow * std::f64::consts::FRAC_1_SQRT_2;
            moved(*allow, 0.0) && moved(part, part) && atoms.iter().any(|a| pen_over(&column, a, *allow, *allow, pts) > *allow)
        })
    }

    /// The part of `lo..hi` that has all contact of [`Self::meets`] within `reach` of `p`, to a tenth of it.
    fn contact(&mut self, p: Point2, (mut lo, mut hi): (f64, f64), reach: f64) -> (f64, f64) {
        let fine = 0.1 * (hi - lo);
        let (mut miss, mut step) = (lo, 0.5 * (hi - lo));
        // Up from the bottom, and then down from the top, while there is no contact in what is left out.
        while step > fine {
            if !self.meets(p, (lo, miss + step), reach) {
                miss += step;
            }
            step *= 0.5;
        }
        lo = miss;
        let (mut miss, mut step) = (hi, 0.5 * (hi - lo));
        while step > fine {
            if !self.meets(p, (miss - step, hi), reach) {
                miss -= step;
            }
            step *= 0.5;
        }
        hi = miss;
        (lo, hi)
    }

    /// Whether the cutter meets metal of the column over `p` from `lo` to `hi` that
    /// no cut of `cuts` took.
    fn stands(&mut self, cuts: &mut PosedCuts, p: Point2, (lo, hi): (f64, f64)) -> bool {
        if !self.meets(p, (lo, hi), 0.0) {
            return false;
        }
        let at = |z: f64| Point3::new(p.x, p.y, z);
        // The cuts are asked only about a piece that the rapid meets at its two ends. One that goes on past the
        // contact is most often in no single cut, and to find that out all of them are read.
        if self.meets(p, (lo, lo), 0.0) && self.meets(p, (hi, hi), 0.0) && cuts.took(&[at(lo), at(hi)]) {
            return false;
        }
        let mid = 0.5 * (lo + hi);
        if !mid.is_finite() {
            return true;
        }
        if hi - lo > FINE {
            return self.stands(cuts, p, (lo, mid)) || self.stands(cuts, p, (mid, hi));
        }
        // The rapid and the cuts are read at the same point. A rapid starts where its cut
        // ended: a piece with one end past the allowance is not deep at a point of the other.
        self.meets(p, (mid, mid), 0.0) && !cuts.took(&[at(mid)])
    }
}

/// A height that no point of the posed cutter is under, along all `pieces`.
fn lowest(pieces: &[Piece], cutter: &Cutter) -> f64 {
    let reach = cutter.atoms().iter().map(|a| a.z1).fold(0.0, f64::max);
    let r = cutter.atoms().iter().map(Atom::rho_max).fold(0.0, f64::max);
    let of = |&(p, q, a): &Piece| p.z.min(q.z) - r * a[0].hypot(a[1]) + (reach * a[2]).min(0.0);
    pieces.iter().map(of).fold(f64::INFINITY, f64::min)
}

/// Whether one straight cut before the rapid `i`, at the one pose of the rapid, has the whole way of it: so a
/// rapid back along its own cut. Its seams with the metal beside it are as long as the way, and no square there is
/// dropped.
fn went_there(pieces: &[Piece], (path, poses): (&Toolpath, &[(Pose, Pose)]), i: usize) -> bool {
    let &[(a, b, axis)] = pieces else { return false };
    let same = |p: Pose| p.and_then(normalize_axis).is_some_and(|p| (0..3).all(|k| (p[k] - axis[k]).abs() <= 1e-9));
    path.moves.iter().zip(poses).take(i).any(|(m, &(from, to))| {
        let on = |p: Point3| dist_to(p, m.from, m.to) <= 1e-6;
        m.kind != MoveKind::Rapid && m.arc.is_none() && same(from) && same(to) && on(a) && on(b)
    })
}

/// From `p` to the straight way `a -> b`. A number that is not finite is no way.
fn dist_to(p: Point3, a: Point3, b: Point3) -> f64 {
    let (u, v) = ([b.x - a.x, b.y - a.y, b.z - a.z], [p.x - a.x, p.y - a.y, p.z - a.z]);
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let t = if dot(u, u) > 0.0 { (dot(u, v) / dot(u, u)).clamp(0.0, 1.0) } else { 0.0 };
    let w = [0, 1, 2].map(|k| v[k] - t * u[k]);
    let d = dot(w, w).sqrt();
    if d.is_finite() { d } else { f64::INFINITY }
}

/// Whether the rapid `i` along `pieces`, seen from +Z along `a -> b`,
/// takes a posed cutter through the metal of `bar` that the cuts
/// before it left. `d` is the radius of the footprint. `path` and `poses` are of the
/// whole program.
pub(super) fn in_bar(
    rest: &Rest,
    cutter: &Cutter,
    bar: RoundBar,
    (pieces, path, poses): (&[Piece], &Toolpath, &[(Pose, Pose)]),
    (a, b): (Point2, Point2),
    d: f64,
    i: usize,
) -> bool {
    let cx = rest.cx();
    let slack = if cx.gouge_tol.is_finite() { cx.gouge_tol.max(0.0) } else { 0.0 };
    let r = cx.tool.radius + slack;
    let atoms = cutter.atoms();
    let sound = [a.x, a.y, b.x, b.y].into_iter().all(f64::is_finite)
        && pieces.iter().all(|(p, q, _)| p.is_finite() && q.is_finite());
    if !sound || atoms.is_empty() || !(d.is_finite() && d > 0.0 && r.is_finite() && r > 0.0) {
        return true; // nothing can be read: the conviction stands
    }
    let mut atoms = atoms;
    if cutter.undercut.is_none() && cutter.pilot_band() <= 0.0 && went_there(pieces, (path, poses), i) {
        // What the cutting part meets there, that cut took. Its shank took nothing.
        let top = cutter.flute_len + 1e-9;
        atoms.retain(|a| a.z1 > top);
        if atoms.is_empty() {
            return false;
        }
    }
    let ways = pieces
        .iter()
        .map(|&(p, q, axis)| {
            let fr = Frame::new(p, Some(axis).filter(|v| !is_upright(v)));
            (fr, fr.local(q))
        })
        .collect();
    let bottom = lowest(pieces, cutter);
    let mut tool = Swept { atoms, ways, allow: slack, pts: Vec::with_capacity(16) };

    let (s_lo, s_hi) = bar.shadow();
    let lo = Point2::new((a.x.min(b.x) - d).max(s_lo.x), (a.y.min(b.y) - d).max(s_lo.y));
    let hi = Point2::new((a.x.max(b.x) + d).min(s_hi.x), (a.y.max(b.y) + d).min(s_hi.y));
    if lo.x > hi.x || lo.y > hi.y {
        return false;
    }
    let cuts = rest.cut();
    let chords: Vec<usize> = rest.near_capsule(a, b, d + slack).into_iter().filter(|&k| cuts.get(k).is_some_and(|c| c.3 < i)).collect();
    let min_half = slack.max(MIN_HALF).min(d * 0.25).max(0.005);
    let half = 0.5 * (hi.x - lo.x).max(hi.y - lo.y).max(min_half * 2.0);
    let mut islands: Islands = HashMap::new();
    let below = bar.upside_down();
    // The whole way in coarse squares first, then each of them to its end: a hit at the end of a long way is
    // found soon, and the list stays short. The order does not change the answer.
    let coarse = d * COARSE;
    let mut open = VecDeque::from([(Point2::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y)), half, chords)]);
    let limit = max_squares((b.x - a.x).hypot(b.y - a.y));
    let mut squares = 0_usize;
    // Read only where the cutter meets a square.
    let mut posed: Option<PosedCuts> = None;
    while let Some((p, half, chords)) = if open.front().is_some_and(|s| s.1 > coarse) { open.pop_front() } else { open.pop_back() } {
        if squares.is_multiple_of(STOP_EVERY) && crate::stop::requested() {
            return false; // the job is refused as a whole
        }
        squares += 1;
        if squares > limit {
            return true;
        }
        let hd = half * std::f64::consts::SQRT_2;
        let far = dist2_seg(p, a, b).sqrt();
        if far > d + hd {
            continue;
        }
        let Some(mut high) = bar.top_near(p, hd) else {
            continue;
        };
        // The deepest cut that takes each column within `reach` of `p`. The chords
        // ascend in Z and a part island only shrinks as Z rises, so the ones that
        // are clear of the island are the last ones.
        let mut floor = |reach: f64| {
            let near = (r - reach).max(0.0) + 1e-9;
            let over: Vec<usize> = if r > reach {
                chords.iter().copied().filter(|&k| cuts.get(k).is_some_and(|c| dist2_seg(p, c.0, c.1) <= near * near)).collect()
            } else {
                Vec::new()
            };
            let held = over.partition_point(|&k| cuts.get(k).is_some_and(|c| !clear_of_island(rest, c, p, reach, (lo, hi), &mut islands)));
            over.get(held).and_then(|&k| cuts.get(k)).map_or(f64::INFINITY, |c| c.2)
        };
        high = high.min(floor(hd));
        let under = below.top_near(p, hd).map_or(f64::NEG_INFINITY, |z| -z);
        let foot = under.max(bottom);
        if foot >= high || !tool.meets(p, (foot, high), hd) {
            continue;
        }
        let posed = posed.get_or_insert_with(|| PosedCuts::near(rest, (path, poses), cutter, (a, b, d), i, slack));
        if let Some(top) = bar.top_at(p).filter(|_| far <= d) {
            let top = top.min(floor(0.0));
            let foot = below.top_at(p).map_or(f64::NEG_INFINITY, |z| -z).max(bottom);
            if foot < top && tool.stands(posed, p, (foot, top)) {
                return true;
            }
        }
        if rest.law_failed() {
            return true;
        }
        if half <= min_half {
            continue; // the smallest square: its centre decided
        }
        // The cut that took the column in the middle most often took all of the square.
        let (from, to) = tool.contact(p, (foot, high), hd);
        let corner = |k: u8| {
            let side = |bit: u8| if k & bit == 0 { -half } else { half };
            Point3::new(p.x + side(1), p.y + side(2), if k & 4 == 0 { from } else { to })
        };
        if posed.last_took(&[0, 1, 2, 3, 4, 5, 6, 7].map(corner)) {
            continue;
        }
        let half = 0.5 * half;
        let reach = r + half * std::f64::consts::SQRT_2 + 1e-9;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let q = Point2::new(p.x + sx * half, p.y + sy * half);
            let near = chords.iter().copied().filter(|&k| cuts.get(k).is_some_and(|c| dist2_seg(q, c.0, c.1) <= reach * reach)).collect();
            open.push_back((q, half, near));
        }
    }
    false
}

#[cfg(test)]
#[path = "rapids_posed_bar_tests.rs"]
mod tests;
