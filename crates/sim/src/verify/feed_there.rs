//! Laws (c4) and (c5) for a place of the path that is not its own (#9342): the shank and the holder on a feed, read against the stock
//! that stands at a copy of a pattern folder. Our own reading of the shop rule "holder and shank stay clear of standing stock"
//! (machine-tool handbooks) on the verifier's rest model; no vendor material consulted.
//!
//! [`super::kerf_reach`] and [`super::wide_reach`] read a feed at the first place: the outline of the raw stock there says where
//! material is. At a copy a grid says it, and past that grid is air. Two readings, and a feed is named only when both find stock:
//!
//! 1. [`feed_suspects`] and [`feeds_unproved`]: each band of the shank and the holder over the solids that stand there. No grid is
//!    read, so a holder that passes beside a block by less than a cell is clear.
//! 2. [`FeedsThere::hits`]: the questions of the two laws, with the lower of the grid and of what this path cut before.
//!
//! The cutter is not read: a feed cuts stock. A feed of a canned cycle is not read, and no mode that the two laws do not read. A
//! number that is not finite proves nothing: such a feed stays in the list.

use super::kerf_reach::{buried, kerf_bands, left::Left, stands_down};
use super::prior::column_ahead;
use super::rapid_stack::{clears, over_the_top};
use super::reach_points::reach_step;
use super::rest::Rest;
use super::types::VerifyContext;
use super::upright::is_upright;
use super::wide_reach::{Ahead, Law};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::stock_sim::Columns;

/// The straight parts of `m`, each with its low end. `None`: the feed leans, or a number is not finite.
fn parts(m: &Move, chord_tol: f64) -> Option<Vec<(Point2, Point2, f64)>> {
    if !(m.from.is_finite() && m.to.is_finite() && m.axis.is_none_or(|a| is_upright(&a))) {
        return None;
    }
    let part = |(a, b): (crate::geometry::Point3, crate::geometry::Point3)| (Point2::new(a.x, a.y), Point2::new(b.x, b.y), a.z.min(b.z));
    Some(m.segments3(chord_tol).into_iter().map(part).collect())
}

/// The bands of the shank and the holder: `(bottom over the tip, radius)`. An arc stands outside of its chords by the tolerance.
fn bands(cx: &VerifyContext) -> Vec<(f64, f64)> {
    let cutter = super::Cutter::judged(cx.tool, cx.cutter);
    let more = cx.model_excess.max(0.0) + cx.gouge_tol.max(0.0);
    cutter.shank_bands().into_iter().chain(cutter.holder_bands()).filter(|b| b.2 > 0.0 && b.1 > 0.0).map(|(above, r, _)| (above, r + more)).collect()
}

/// The feeds of `path` with a band of the shank or the holder under the top of the stock. Cheap: no solid and no cut is read.
#[must_use]
pub fn feed_suspects(path: &Toolpath, cx: &VerifyContext) -> Vec<usize> {
    if stands_down(cx) {
        return Vec::new();
    }
    let bands = bands(cx);
    let cycles = path.cycles.iter().map(|c| c.first_move).min().unwrap_or(usize::MAX);
    let under = |m: &Move| {
        // The ends hold the low point of each move, an arc too.
        let ends = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y), m.from.z.min(m.to.z));
        let upright = m.from.is_finite() && m.to.is_finite() && m.axis.is_none_or(|a| is_upright(&a));
        !bands.is_empty() && !(upright && bands.iter().all(|b| over_the_top(cx, ends, *b)))
    };
    path.moves.iter().enumerate().take(cycles).filter(|(_, m)| m.kind != MoveKind::Rapid && under(m)).map(|(i, _)| i).collect()
}

/// The feeds of `suspects` with a band that `solid`, a closed shell, does not clear. The stock is inside of it, grown by
/// `cx.model_excess`.
#[must_use]
pub fn feeds_unproved(path: &Toolpath, cx: &VerifyContext, solid: &[Triangle], suspects: &[usize]) -> Vec<usize> {
    let bands = bands(cx);
    let none = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let [x0, y0, x1, y1] = solid.iter().flat_map(|t| [t.a, t.b, t.c]).fold(none, |s, p| [s[0].min(p.x), s[1].min(p.y), s[2].max(p.x), s[3].max(p.y)]);
    let widest = bands.iter().map(|b| b.1).fold(0.0, f64::max);
    // The box round the solid answers for almost each part of a long path.
    let far = |(a, b, _): (Point2, Point2, f64)| a.x.max(b.x) + widest < x0 || a.x.min(b.x) - widest > x1 || a.y.max(b.y) + widest < y0 || a.y.min(b.y) - widest > y1;
    let clear = |i: usize| {
        path.moves.get(i).and_then(|m| parts(m, cx.gouge_tol)).is_some_and(|parts| {
            parts.iter().all(|&at| far(at) || bands.iter().all(|&band| over_the_top(cx, at, band) || clears(cx, at, band, solid)))
        })
    };
    suspects.iter().copied().filter(|&i| !clear(i)).collect()
}

/// The path, and what it cuts itself.
pub struct FeedsThere<'c, 'a> {
    path: &'c Toolpath,
    cx: &'c VerifyContext<'a>,
    rest: Rest<'c, 'a>,
}

impl<'c, 'a> FeedsThere<'c, 'a> {
    /// `cx.stock_top_z` is at or over the top of all the stock that is read. `bodies` as [`super::verify_bodies`] reads them.
    #[must_use]
    pub fn new(path: &'c Toolpath, cx: &'c VerifyContext<'a>, bodies: &'c [std::ops::Range<usize>]) -> Self {
        Self { path, cx, rest: Rest::new(path, cx, cx.gouge_tol, bodies) }
    }

    /// The feeds of `suspects` whose shank or holder meets the stock of `there`: what the program ahead left at that place, air
    /// past its columns. A section of the part that cannot be read proves nothing: each of them stays. Over air no section is asked,
    /// because what this path left there is no stock.
    #[must_use]
    pub fn hits(&self, suspects: &[usize], there: &Columns<'_>) -> Vec<usize> {
        let (cx, tol) = (self.cx, self.cx.gouge_tol);
        if stands_down(cx) {
            return Vec::new();
        }
        self.rest.clear_law_failed();
        let kerf = kerf_bands(cx);
        let cutter = super::Cutter::judged(cx.tool, cx.cutter);
        let step = reach_step(cx.tool.radius, &kerf, tol);
        let wide = Law::of(cx, &self.rest, self.path, tol, true);
        let ahead = Ahead::of(there, cx.z_tol);
        let meets = |i: usize| {
            let Some(m) = self.path.moves.get(i) else { return true };
            // The grid comes first: it is a look at a few cells, and over air what this path cut says nothing.
            let left = Left { rest: &self.rest, path: self.path, cutter: &cutter, at: i, tol: cx.tightened(tol) };
            let top = |q: Point2| column_ahead(there, q).map_or(cx.stock_top_z, |t| cx.stock_top_z.min(t));
            buried(m, cx, &kerf, (tol, step), &|q, h| left.stands(q, top(q), h), &|_| true) || wide.as_ref().is_some_and(|law| law.meets(m, i, Some(&ahead)))
        };
        let mut hit = Vec::new();
        for &i in suspects {
            // One copy of a long path takes seconds. A scan that ends early proves nothing: each of them stays.
            if crate::stop::requested() {
                return suspects.to_vec();
            }
            if meets(i) {
                hit.push(i);
            }
        }
        if self.rest.law_failed() { suspects.to_vec() } else { hit }
    }
}

#[cfg(test)]
#[path = "feed_there_tests.rs"]
mod tests;
