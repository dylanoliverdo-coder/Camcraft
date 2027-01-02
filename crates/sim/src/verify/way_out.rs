//! The straight way up of a tool that keeps its angle (#9847): the posts
//! send Z home before a tilted head turns back, so from the last position
//! the whole assembly goes along machine Z while it leans. With the head
//! past upright the tool comes from below, and that way can go through the
//! metal over it. The rise is one straight sweep at one pose: the solid law
//! reads it against a mesh ([`super::solid`]), and a height field is met
//! where its material stands over the lowest point of the tool in a column.
//! The spindle nose rides past the holder (#10026) and is read as it is.
//! Provenance: our own design over our own solid law; the lowest point of a
//! leaning cylinder on a vertical line is the line and cylinder intersection
//! of analytic geometry.

use super::probe::Cutter;
use super::solid::{envelope_rapid_hits, SolidLaw};
use super::types::Warning;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::Columns;
use crate::tools::ToolGeom;

/// How far the rise goes past the highest point of the metal, mm.
const PAST: f64 = 1.0;
/// The length of a move that stands in for no travel, mm.
const STANDING: f64 = 1e-3;
/// A column this close to the floor of the stock is empty, mm.
const LEVEL: f64 = 1e-6;
/// A direction shorter than this across the tool is along it.
const ALONG: f64 = 1e-12;

/// The last position of a tool, and the way that the machine moves it from
/// there. Each direction is a unit vector in the frame of the metal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WayOut {
    pub tip: Point3,
    /// From the tip to the shank.
    pub axis: [f64; 3],
    /// Up on the machine.
    pub up: [f64; 3],
    /// The spindle nose over the holder, as (radius, length), where the machine
    /// states it: the housing that the fixture laws read.
    pub nose: Option<(f64, f64)>,
}

impl WayOut {
    /// The angle of the tool from the upright, degrees: over 90 the tool
    /// comes from below.
    #[must_use]
    pub fn tilt_deg(&self) -> f64 {
        dot(self.axis, self.up).clamp(-1.0, 1.0).acos().to_degrees()
    }

    /// The way up as one rapid of `h` mm.
    #[must_use]
    pub fn path(&self, h: f64) -> Toolpath {
        let (p, u) = (self.tip, self.up);
        let to = Point3::new(p.x + u[0] * h, p.y + u[1] * h, p.z + u[2] * h);
        Toolpath::new(vec![Move { axis: Some(self.axis), ..Move::new(MoveKind::Rapid, p, to, None) }])
    }

    /// The rise that takes the whole of `cutter` over each of `points`, mm.
    #[must_use]
    pub fn over(&self, points: impl Iterator<Item = Point3>, cutter: &Cutter) -> f64 {
        let high = points.map(|p| dot([p.x, p.y, p.z], self.up)).fold(f64::NEG_INFINITY, f64::max);
        let bands = self.bands(cutter);
        let reach = bands.iter().map(|b| b.1).fold(0.0, f64::max) + bands.iter().map(|b| b.2).fold(0.0, f64::max);
        let h = high - dot([self.tip.x, self.tip.y, self.tip.z], self.up) + reach;
        if h.is_finite() { h.max(0.0) + PAST } else { PAST }
    }

    /// Does `cutter`, or the nose over it, go into the solid of `facets` by more
    /// than `allow` mm on the way up? `None`: the solid or the tool cannot be read.
    #[must_use]
    pub fn meets(&self, facets: &[Triangle], cutter: &Cutter, allow: f64) -> Option<bool> {
        let h = self.over(facets.iter().flat_map(|t| [t.a, t.b, t.c]), cutter);
        Some(self.sweep(h, facets, cutter, allow)? || self.nose_meets(facets, cutter, allow)?)
    }

    /// [`Self::meets`] for the nose alone; no nose meets nothing.
    #[must_use]
    pub fn nose_meets(&self, facets: &[Triangle], cutter: &Cutter, allow: f64) -> Option<bool> {
        let Some((radius, len)) = self.nose else { return Some(false) };
        // The nose is a plain cylinder that stands on the top of the assembly.
        let k = top(cutter);
        let (p, a) = (self.tip, self.axis);
        let foot = Self { tip: Point3::new(p.x + a[0] * k, p.y + a[1] * k, p.z + a[2] * k), nose: None, ..*self };
        let body = ToolGeom { radius, nose_radius: 0.0, flute_len: len, shank_radius: radius, shank_len: 0.0, holder_radius: radius, holder_len: 0.0 };
        foot.meets(facets, &Cutter::flat(&body), allow)
    }

    /// Is `cutter` in the solid of `facets` before it goes up? The nose is not read.
    #[must_use]
    pub fn stands_in(&self, facets: &[Triangle], cutter: &Cutter, allow: f64) -> Option<bool> {
        self.sweep(STANDING, facets, cutter, allow)
    }

    fn sweep(&self, h: f64, facets: &[Triangle], cutter: &Cutter, allow: f64) -> Option<bool> {
        let path = self.path(h);
        if !path.all_finite() || !self.axis.iter().chain(&self.up).all(|c| c.is_finite()) {
            return None;
        }
        let hits = envelope_rapid_hits(&path, facets, cutter, &SolidLaw { step: PAST, allow, hole_walls: false }, None);
        if hits.iter().any(|w| matches!(w, Warning::EnvelopeUnjudged { .. })) {
            return None;
        }
        Some(!hits.is_empty())
    }

    /// Does a column of `stock` stand over the tool, more than `allow` mm? For
    /// a machine whose up is the +Z of the columns. A column counts for its
    /// whole cell, so the read is never less than the stock. `floor` is the
    /// lowest point of the uncut stock: a column that is cut down to it is empty,
    /// and a tool that comes from below is under it.
    #[must_use]
    pub fn meets_columns(&self, stock: &Columns<'_>, floor: f64, cutter: &Cutter, allow: f64) -> bool {
        let half = 0.5 * stock.cell() * std::f64::consts::SQRT_2;
        let bands = self.bands(cutter);
        (0..stock.ny()).any(|iy| {
            (0..stock.nx()).any(|ix| {
                let top = stock.top_at(ix, iy);
                if top <= floor + LEVEL {
                    return false;
                }
                let c = stock.center(ix, iy);
                // A top that is no number gives no verdict: it counts where the tool is.
                bands.iter().filter_map(|&b| self.lowest(b, half, [c.x, c.y])).any(|low| top.is_nan() || top > low + allow)
            })
        })
    }

    /// The cylinders that go up, as (from, to, radius) along the tool.
    fn bands(&self, cutter: &Cutter) -> Vec<(f64, f64, f64)> {
        let nose = self.nose.map(|(r, len)| (top(cutter), top(cutter) + len, r));
        bands(cutter).into_iter().chain(nose).collect()
    }

    /// The lowest Z of the cylinder `(from, to, radius)` along the tool, grown
    /// by `grow`, on the vertical line at `xy`; `None` where the line misses it.
    fn lowest(&self, (from, to, r): (f64, f64, f64), grow: f64, xy: [f64; 2]) -> Option<f64> {
        let (a, r) = (self.axis, r + grow);
        let (from, to) = (from - grow, to + grow);
        // The line is q + z * Z from the tip: its part along the tool is s + z * a.z.
        let q = [xy[0] - self.tip.x, xy[1] - self.tip.y];
        let s = q[0] * a[0] + q[1] * a[1];
        let across = 1.0 - a[2] * a[2];
        let away = q[0] * q[0] + q[1] * q[1] - s * s;
        let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
        if across > ALONG {
            // across * z^2 - 2 s a.z z + away <= r^2
            let mid = s * a[2] / across;
            let root = mid * mid - (away - r * r) / across;
            if root < 0.0 {
                return None;
            }
            (lo, hi) = (mid - root.sqrt(), mid + root.sqrt());
        } else if away > r * r {
            return None;
        }
        if a[2].abs() > ALONG {
            let (p, q) = ((from - s) / a[2], (to - s) / a[2]);
            (lo, hi) = (lo.max(p.min(q)), hi.min(p.max(q)));
        } else if s < from || s > to {
            return None;
        }
        (lo <= hi && lo.is_finite()).then_some(self.tip.z + lo)
    }
}

/// The cylinders that hold the assembly, as (from, to, radius) along the tool.
fn bands(c: &Cutter) -> Vec<(f64, f64, f64)> {
    let above = c.shank_bands().into_iter().chain(c.holder_bands()).map(|(at, r, len)| (at, at + len, r));
    std::iter::once((0.0, c.flute_len, c.radius)).chain(above).filter(|b| b.1 > b.0 && b.2 > 0.0).collect()
}

/// The top of the assembly along the tool, where the nose stands.
pub(super) fn top(c: &Cutter) -> f64 {
    bands(c).iter().map(|b| b.1).fold(0.0, f64::max)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
#[path = "way_out_tests.rs"]
mod tests;
