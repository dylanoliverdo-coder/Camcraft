//! Law (d4) for a place of the path that is not its own (#9347): a feed that goes straight down with a tool that does not cut at
//! its centre, read against the stock of a copy of a pattern folder. Our own reading of the shop rule "a tool with no edge at its
//! centre does not plunge into solid" (machine-tool handbooks); no vendor material consulted.
//!
//! [`super::thin_stock`] reads such a feed at the first place. This reading takes the solids that stand at another place, in the
//! frame of the path. It counts the lines through them as that law does, so stock that is thinner than a grid cell is seen. Three
//! things take stock away: the cuts of this path before the feed, the whole path at the copies that the post writes before this
//! one, and the program ahead, on a grid that the caller cut for this place.

use super::laws::xy;
use super::probe::Cutter;
use super::rapids::footprint;
use super::rest::Rest;
use super::thin_stock::{FEED_RIM_MARGIN, GRAZE, metal_between};
use super::types::VerifyContext;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::stock_sim::Dexel;

/// The stock at one place of the path.
pub struct StockThere<'a> {
    /// The solids that stand there, each one a closed shell, in the frame of the path.
    pub solids: &'a [&'a [Triangle]],
    /// The largest distance that the true stock stands past its mesh.
    pub error: f64,
    /// From each copy that is written before this one to this one.
    pub before: &'a [[f64; 3]],
    /// What the program ahead surely left; no grid is the raw stock.
    pub ahead: Option<&'a Dexel>,
}

/// The part of the radius round the axis that such a tool does not cut, and the sine of the steepest lean of a feed that still drives
/// this part into the stock. The planner's law has the same number (`plunge_law::CORE` of the motion crate).
const CORE: f64 = 0.5;

fn across(m: &Move) -> f64 {
    (m.to.x - m.from.x).hypot(m.to.y - m.from.y)
}

/// Is `m` a feed straight down, or one that leans by 30 degrees at the most? A number that is not finite is one.
fn goes_down(m: &Move, z_tol: f64) -> bool {
    if m.kind == MoveKind::Rapid || m.arc.is_some() {
        return false;
    }
    if !(m.from.is_finite() && m.to.is_finite()) {
        return true;
    }
    let (run, drop) = (across(m), m.from.z - m.to.z);
    drop > z_tol && (run <= z_tol || run <= CORE * run.hypot(drop))
}

/// The feeds of `path` that go straight down and end under the top of the stock. The caller says for which operations such a feed is a fault.
#[must_use]
pub fn feeds_straight_down(path: &Toolpath, cx: &VerifyContext) -> Vec<usize> {
    // A height that is no number is under the top.
    let under = |m: &Move| m.to.z.partial_cmp(&(cx.stock_top_z - GRAZE)).is_none_or(|o| o.is_lt());
    path.moves.iter().enumerate().filter(|(_, m)| goes_down(m, cx.z_tol) && under(m)).map(|(i, _)| i).collect()
}

/// The path, and what it cuts itself.
pub struct PlungesThere<'c, 'a> {
    path: &'c Toolpath,
    cx: &'c VerifyContext<'a>,
    rest: Rest<'c, 'a>,
    cutter: Cutter,
}

impl<'c, 'a> PlungesThere<'c, 'a> {
    /// `cx.stock_top_z` is at or over the top of all the stock that is read. `bodies` as [`super::verify_bodies`] reads them.
    #[must_use]
    pub fn new(path: &'c Toolpath, cx: &'c VerifyContext<'a>, bodies: &'c [std::ops::Range<usize>]) -> Self {
        Self { path, cx, rest: Rest::new(path, cx, cx.gouge_tol, bodies), cutter: Cutter::judged(cx.tool, cx.cutter) }
    }

    /// Does move `at` go down into stock that stands there? What cannot be read is stock.
    #[must_use]
    pub fn into_stock(&self, at: usize, stock: &StockThere<'_>) -> bool {
        let Some(m) = self.path.moves.get(at) else { return true };
        if !(m.from.is_finite() && m.to.is_finite() && stock.error.is_finite()) {
            return true;
        }
        let (centre, error) = (xy(&m.to), stock.error.max(0.0));
        // A feed that leans cuts with its side, so only the part with no edge is read. Straight down it is the whole disc, as in law (d4).
        let whole = if across(m) <= self.cx.z_tol { self.cx.tool.radius } else { CORE * self.cx.tool.radius };
        let disc = whole - self.cx.tightened(self.cx.gouge_tol).max(FEED_RIM_MARGIN);
        // Only a facet over or under the disc is on a line through it.
        let reach = self.cx.tool.radius + error + 0.01;
        let near: Vec<Vec<Triangle>> = stock.solids.iter().map(|s| s.iter().copied().filter(|t| meets(t, centre, reach)).collect()).collect();
        if near.iter().all(Vec::is_empty) {
            return false;
        }
        let hit = footprint(centre, disc).any(|(q, rho)| {
            let tip = m.to.z + self.cutter.lift_at(rho);
            let top = self.left(q, at, stock).min(m.from.z);
            // The mesh error grows the raw stock, and not what a cut left.
            top - tip > GRAZE && around(q, error).any(|p| near.iter().any(|s| metal_between(s.iter(), p, tip - error, top + error)))
        });
        hit || self.rest.law_failed()
    }

    /// The height that the cuts left at `q`, at the most.
    fn left(&self, q: Point2, at: usize, stock: &StockThere<'_>) -> f64 {
        let own = self.rest.surface_before(q, at);
        let earlier = stock.before.iter().map(|v| self.rest.surface_before(Point2::new(q.x + v[0], q.y + v[1]), usize::MAX) - v[2]);
        let ahead = stock.ahead.and_then(|d| d.col(q).map(|k| d.top_at(k)));
        // `f64::min` drops a height that is no number: it proves no cut.
        earlier.chain(ahead).fold(own, f64::min)
    }
}

/// Does the box round `t` come within `r` of `c`?
fn meets(t: &Triangle, c: Point2, r: f64) -> bool {
    let apart = |a: f64, b: f64, d: f64, c: f64| a.min(b).min(d) > c + r || a.max(b).max(d) < c - r;
    !(apart(t.a.x, t.b.x, t.c.x, c.x) || apart(t.a.y, t.b.y, t.c.y, c.y))
}

/// `q`, and the points at the distance `by` round it.
fn around(q: Point2, by: f64) -> impl Iterator<Item = Point2> {
    let ring = if by > 0.0 { 16 } else { 0 };
    std::iter::once(q).chain((0..ring).map(move |k| {
        let t = std::f64::consts::TAU * f64::from(k) / f64::from(ring);
        Point2::new(q.x + by * t.cos(), q.y + by * t.sin())
    }))
}

#[cfg(test)]
#[path = "plunge_there_tests.rs"]
mod tests;
