//! The reading of law (d7) ([`super`], #9056, #9395) at the points of its lattice: whether the bands of a leaning rapid meet the stock that stands before it. Our own reading of a height field (textbook rasterization); no vendor material consulted.

use super::super::dive_proof::CutAhead;
use super::super::rapid_stack::StandingStock;
use super::super::rapid_stack_lean_cuts::LeaningCuts;
use super::super::rest::Rest;
use super::super::sliced_stock::SlicedStock;
use super::super::types::VerifyContext;
use super::flutes::Wall;
use super::lattice::{cell_of, Lattice, Placed, Points, Tops};
use super::{Pose, PLANE};

use std::cell::OnceCell;

use crate::cl::Toolpath;
use crate::geo2d::Point2;

/// The rapid that is read: its place in the path, and the poses of the path.
pub(super) struct Rapid<'a> {
    pub(super) path: &'a Toolpath,
    pub(super) poses: &'a [(Pose, Pose)],
    pub(super) at: usize,
    /// For an upright rapid (#10002): the height that each cut leaves as an upright disc.
    /// Laws (d) and (d6) read the metal under it, so only the metal over it is read here
    /// ([`Self::read_by_the_discs`]).
    pub(super) discs: Option<&'a dyn Fn(Point2) -> f64>,
}

impl Rapid<'_> {
    /// Whether the laws that read each cut as an upright disc have the reading at `q`, where
    /// a band stands at `stands` and the upright cuts alone leave `own`:
    ///
    /// - the discs leave metal over the band. Law (d) compares with no model excess, so the
    ///   bare height counts here: less the excess, no law read a rapid in that range;
    /// - or no leaning cut hides metal there, and the two readings are of the same metal.
    ///
    /// A height that is no number is read here.
    fn read_by_the_discs(&self, q: Point2, stands: f64, own: f64, z_tol: f64) -> bool {
        self.discs.is_some_and(|z| {
            let z = z(q);
            z > stands + z_tol || z >= own
        })
    }
}

/// The half side of the smallest square of [`cut_away`] (mm): the gouge tolerance.
const SMALLEST: f64 = 0.01;
/// The disc that stands for one point (mm).
const POINT: f64 = 5e-4;

/// Whether the program ahead is proved to have taken the metal over `foot`, the
/// low side of the tool, in the square of half side `half` about `c`. The tool is
/// not at one height over a wall that a cut left, so a square with no proof is
/// divided into four. The smallest one is asked at its centre.
fn cut_away(cut: &CutAhead<'_>, foot: &dyn Fn(Point2) -> f64, c: Point2, half: f64) -> bool {
    let at = |x: f64, y: f64| Point2::new(c.x + x * half, c.y + y * half);
    let mut low = f64::INFINITY;
    for (x, y) in [-1.0, 0.0, 1.0].into_iter().flat_map(|x| [-1.0, 0.0, 1.0].map(|y| (x, y))) {
        let z = foot(at(x, y));
        if z.is_nan() {
            return false;
        }
        low = low.min(z);
    }
    // No tool over it, or no metal over the lowest side of the tool there.
    if low == f64::INFINITY || cut(c, half * std::f64::consts::SQRT_2, low) {
        return true;
    }
    if half <= SMALLEST {
        let z = foot(c);
        return z == f64::INFINITY || cut(c, POINT, z);
    }
    [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].into_iter().all(|(x, y)| cut_away(cut, foot, at(x, y), 0.5 * half))
}

/// Whether one of the `placed` bands meets stock that stands before `rapid`:
/// `rest` has the upright cuts of the path and `lean_cuts` the leaning ones. With
/// `scrape`, stock at a point that the cut just before the rapid came within
/// [`super::SCRAPE`] of is the wall of that cut, and is not read. `ahead` proves
/// what the program ahead took from a cell that its grid still has.
pub(super) fn meets(rest: &Rest, lean_cuts: &LeaningCuts, (stock, ahead): (&StandingStock<'_>, Option<&CutAhead<'_>>), rapid: &Rapid<'_>, placed: &[Placed], scrape: bool) -> bool {
    let cx = rest.cx();
    let narrowest = placed.iter().map(|p| p.band.1).fold(f64::INFINITY, f64::min);
    let l = match Lattice::under(placed.iter(), stock, cell_of(stock, narrowest)) {
        Err(()) => return true,
        Ok(None) => return false, // beside the grid of the program ahead
        Ok(Some(l)) => l,
    };
    let (mut corners, mut centres) = (Points::new(&l, 0.0, 1), Points::new(&l, 0.5, 0));
    for p in placed {
        corners.lay(p);
        centres.lay(p);
    }
    let tops = Tops::new(stock, &l, cx.stock_top_z);
    let excess = cx.model_excess.max(0.0);
    // An outline from slices can end inside the metal: the facets are read there, as law (d) does (#9360).
    let sliced = stock.facets.filter(|_| stock.prior.is_none()).and_then(|f| SlicedStock::of(&VerifyContext { stock_facets: Some(f), ..cx.clone() }));
    // Raw metal at `q` between the band's low side and what still stands there.
    let in_stock = |q: Point2, low: f64, left: f64| {
        stock.outline.map_or_else(|| rest.in_stock(q), |o| o.contains(q)) || sliced.as_ref().is_some_and(|s| s.metal(q, low, left))
    };
    let wall: OnceCell<Option<Wall>> = OnceCell::new();
    // The same bands without the excess: the real tool goes through real cuts alone.
    let flutes = placed.first().and_then(|p| p.flutes).map(|f| f.less(excess));
    let real = |p: &Placed<'_>| Placed { tip: p.tip, a: p.a, band: (p.band.0, (p.band.1 - excess).max(0.0), p.band.2), flutes: flutes.as_ref(), c: p.c, r: p.r };
    let real: Vec<Placed> = if excess > 0.0 && !lean_cuts.is_empty() { placed.iter().map(real).collect() } else { Vec::new() };
    // Whether `top`, the stock ahead of this path, and its cuts leave stock
    // over the band at a point. A height that is no number is stock. `rim` is
    // the top of the whole band where `q` is under its lowest point.
    let struck = |q: Point2, (stands, high): (f64, f64), rim: Option<f64>, top: f64| {
        if stands == f64::INFINITY {
            return false; // no band stands on this point
        }
        let low = stands - excess + cx.z_tol;
        let over = |z: f64| z.partial_cmp(&low).is_none_or(|o| o.is_gt());
        let (top, own) = (top.min(cx.stock_top_z), rest.surface_before(q, rapid.at));
        let left = top.min(own);
        if !over(top) || !over(own) || (stock.prior.is_none() && !in_stock(q, low, left)) {
            return false;
        }
        if rapid.read_by_the_discs(q, stands, own, cx.z_tol) {
            return false;
        }
        let plane = (rim.unwrap_or(high).min(cx.stock_top_z) / PLANE).ceil() * PLANE;
        if cx.model.is_some() && rest.part_over(q, plane, rapid.at) == Some(true) {
            return false;
        }
        if !left.is_finite() {
            return true;
        }
        // The line can miss the band at its rim, so that point is asked by itself.
        let spans = placed.iter().filter_map(|p| p.span(q)).chain(rim.map(|_| (stands, high)));
        if !lean_cuts.is_empty() {
            let mut bare = real.iter().filter_map(|p| p.span(q)).peekable();
            let real_clear = bare.peek().is_none() || lean_cuts.covers_bands(q, rapid.at, bare, Some((stands, high)), 0.0, cx.z_tol, left);
            if real_clear && lean_cuts.covers_bands(q, rapid.at, spans, Some((stands, high)), excess, cx.z_tol, left) {
                return false;
            }
        }
        // A cell that two cuts ahead share is whole on their grid. The squares of
        // one cell about the points of the lattice cover it.
        let foot = |q: Point2| placed.iter().filter_map(|p| p.span(q)).map(|(z, _)| z - excess + cx.z_tol).fold(f64::INFINITY, |a, z| if z.is_nan() { z } else { a.min(z) });
        if stock.prior.is_some() && ahead.is_some_and(|cut| cut(q, POINT, low) && cut_away(cut, &foot, q, 0.5 * l.cell)) {
            return false;
        }
        // Metal that only the excess reaches is asked at the foot of the band.
        let metal = (stands, high.min(left).max(stands));
        !(scrape && wall.get_or_init(|| Wall::before(rapid, cx, l.plan())).as_ref().is_some_and(|w| w.scrapes(q, metal)))
    };
    // The lowest point of each band, exactly.
    let rim = placed.iter().filter_map(|p| p.lowest().map(|low| (p, low))).any(|(p, low)| {
        let (ix, iy) = (((low.x - l.x0) / l.cell).floor(), ((low.y - l.y0) / l.cell).floor());
        if !(ix >= 0.0 && iy >= 0.0 && ix < l.nx as f64 && iy < l.ny as f64) {
            return false; // beside the grid of the program ahead
        }
        struck(Point2::new(low.x, low.y), (low.z, p.high_over(low)), Some(p.top()), tops.cell(ix as usize, iy as usize))
    });
    let of = |p: &Points, ix: usize, iy: usize, top: f64| {
        if top == f64::NEG_INFINITY {
            return false; // no stock in the cells about it
        }
        let span = p.span.get(iy * p.nx + ix).copied().unwrap_or((f64::NAN, f64::NAN));
        struck(p.at(ix, iy), span, None, top)
    };
    // Each centre under its own cell, and each corner one time under the cells round it.
    rim || (0..l.ny).any(|iy| (0..l.nx).any(|ix| of(&centres, ix, iy, tops.cell(ix, iy))))
        || (0..=l.ny).any(|iy| (0..=l.nx).any(|ix| of(&corners, ix, iy, tops.round(ix, iy))))
}

#[cfg(test)]
#[path = "rapid_stack_ahead_tests.rs"]
mod tests;
