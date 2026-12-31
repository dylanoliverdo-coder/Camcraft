//! Issue #9360: the metal of the raw stock that its outline misses, for the cutter's rapid law (d). Provenance: the winding rule of a closed solid's faces along a vertical line (computational geometry textbook material, as in [`super::thin_stock`]); our own reading of the shop rule "never rapid into uncut stock"; no vendor material consulted.
//!
//! The outline of the stock is joined from slices. The widest line of a block
//! that leans, or of a round that lies, is between two of them, so the outline
//! ends inside the metal: 2.65 mm for a block of 60 x 60 on its edge. A cutter
//! that went along that line at rapid read as air.
//!
//! Where the outline has no stock, the law reads the facets themselves: the
//! metal on the vertical line through the sample, from the tool's surface up to
//! what the cuts before the move left. So a hop that is clear over the widest
//! line stays clear. A hop under that line is held: the body of the tool goes
//! through the metal over its tip. Where the outline has stock nothing changes.
//!
//! A stock with one section at each height ([`outline_is_exact`]) has an exact
//! outline and is not read here.
//!
//! The cuts ahead must be proved against that metal too, before they clear a
//! rapid down there ([`super::acquit_dives_by_proof`]).

use super::thin_stock::metal_between;
use super::types::VerifyContext;
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

/// Two heights nearer than this (mm) are one.
const LEVEL: f64 = 1e-6;
/// The largest part of a side wall's normal that can be along the tool.
const UPRIGHT: f64 = 1e-9;
/// The most bins of the index on one side.
const MOST_BINS: usize = 128;
/// How far (mm) a facet is put past its own ends in the index: more than the
/// offset at which [`metal_between`] reads its line.
const PAST: f64 = 1e-5;

/// Whether an outline joined from slices across Z shows all of the solid
/// `facets`: each corner is at the lowest height or at the highest, and each
/// facet that joins the two is a side wall. A number that is not finite proves
/// nothing.
#[must_use]
pub fn outline_is_exact(facets: &[Triangle]) -> bool {
    let (lo, hi) = ends(facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]));
    let finite = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    facets.iter().all(|t| {
        let p = [t.a, t.b, t.c];
        let low = p.map(|p| (p.z - lo).abs() <= LEVEL);
        let high = p.map(|p| (p.z - hi).abs() <= LEVEL);
        if !p.into_iter().all(finite) || !(0..3).all(|k| low[k] || high[k]) {
            return false;
        }
        let (u, v) = (t.b - t.a, t.c - t.a);
        let n = [u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        low == [true; 3] || high == [true; 3] || n[2].abs() <= UPRIGHT * len
    })
}

/// The facets of a stock whose outline can miss metal, in bins over XY.
pub struct SlicedStock<'a> {
    facets: &'a [Triangle],
    lo: Point2,
    hi: Point2,
    /// The sides of one bin.
    side: (f64, f64),
    n: usize,
    bins: Vec<Vec<usize>>,
    /// A facet has a number that is not finite: no line can be read.
    unread: bool,
}

impl<'a> SlicedStock<'a> {
    /// `None`: the context names no facets, or their outline is exact.
    #[must_use]
    pub fn of(cx: &VerifyContext<'a>) -> Option<Self> {
        let facets = cx.stock_facets.filter(|f| !f.is_empty() && !outline_is_exact(f))?;
        let corners = || facets.iter().flat_map(|t| [t.a, t.b, t.c]);
        let unread = !corners().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
        let ((x0, x1), (y0, y1)) = (ends(corners().map(|p| p.x)), ends(corners().map(|p| p.y)));
        let n = ((facets.len() as f64).sqrt().ceil() as usize).clamp(1, MOST_BINS);
        let side = |lo: f64, hi: f64| ((hi - lo) / n as f64).max(PAST);
        let mut s = Self {
            facets,
            lo: Point2::new(x0, y0),
            hi: Point2::new(x1, y1),
            side: (side(x0, x1), side(y0, y1)),
            n,
            bins: vec![Vec::new(); n * n],
            unread,
        };
        if unread {
            return Some(s);
        }
        for (k, t) in facets.iter().enumerate() {
            let ((x0, x1), (y0, y1)) = (ends([t.a.x, t.b.x, t.c.x].into_iter()), ends([t.a.y, t.b.y, t.c.y].into_iter()));
            let (from, to) = (s.bin(x0 - PAST, y0 - PAST), s.bin(x1 + PAST, y1 + PAST));
            for iy in from.1..=to.1 {
                for ix in from.0..=to.0 {
                    if let Some(b) = s.bins.get_mut(iy * n + ix) {
                        b.push(k);
                    }
                }
            }
        }
        Some(s)
    }

    /// The bin of a point; one off the stock has the nearest bin. The casts
    /// saturate.
    fn bin(&self, x: f64, y: f64) -> (usize, usize) {
        let at = |v: f64, lo: f64, side: f64| (((v - lo) / side).floor().max(0.0) as usize).min(self.n - 1);
        (at(x, self.lo.x, self.side.0), at(y, self.lo.y, self.side.1))
    }

    /// Whether metal stands on the vertical line through `q` between the
    /// heights `lo` and `hi`. A stock that cannot be read has metal there.
    pub(super) fn metal(&self, q: Point2, lo: f64, hi: f64) -> bool {
        if self.unread {
            return lo.partial_cmp(&hi).is_none_or(std::cmp::Ordering::is_lt);
        }
        let (ix, iy) = self.bin(q.x, q.y);
        let near = self.bins.get(iy * self.n + ix).into_iter().flatten().filter_map(|&k| self.facets.get(k));
        metal_between(near, q, lo, hi)
    }
}

fn ends(v: impl Iterator<Item = f64>) -> (f64, f64) {
    v.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

#[path = "sliced_stock_capsule.rs"]
mod capsule;

#[cfg(test)]
#[path = "sliced_stock_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "sliced_stock_capsule_tests.rs"]
mod capsule_tests;
