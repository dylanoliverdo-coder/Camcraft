//! How a multi-axis contour leaves a cut (#9418). A leaned ball that rises
//! straight up in Z takes its side through the stock that stands over the
//! cut. So where that rise is not clear, the tool first goes back along its
//! OWN axis, only until the rise is clear, and then it rises.
//!
//! - **What stands.** The rise is judged against the part, and against the
//!   raw stock. Where the raw stock is in the way, the caller is asked if
//!   the operations ahead took that metal ([`LeaveStock::open`]). If so,
//!   the ball rises from where it stands: there is nothing to go round.
//! - **The slide is a feed.** It runs back through the slot that the flutes
//!   have just cut, and that slot can be deep in stock. A rapid does not
//!   belong there: a control can run G0 as a dogleg, and a dogleg leaves the
//!   slot. A feed stays on its line.
//! - **No clear way.** A part in the way of the slide can leave no length
//!   that clears the stock. The tool then rises at feed, not at rapid, and
//!   the path has a note. The laws of the post hold that program.
//!
//! The link audit ([`super::curve_links`]) sweeps each of these moves
//! against the part. An upright tool rises in Z: that is its axis.
//!
//! Provenance: the ball is a sphere on the tool axis, and the clearance is
//! the segment-triangle distance of the link audit, whose source
//! [`super::curve_links`] names. Our own geometry, no vendor material.

use crate::cl::{MoveKind, PathBuilder, Toolpath, is_vertical};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::avoid::Shank;
use super::curve::{CurveParams, contour_curve_in};
use super::curve_links::seg_tri;
use super::stamp_rapid::LIFT;
use super::tilt::AxisControl;

/// The most steps of one search for the slide.
const MOST_STEPS: usize = 4000;
/// The step of the search (mm) up to [`NEAR`], and past it.
const STEP: (f64, f64) = (0.1, 0.5);
const NEAR: f64 = 2.0;

/// The note of a path that found no way round the stock.
pub(super) const BLOCKED: &str = "a leaned cut has stock over it, and the part is in the way of a retract \
    along the tool axis: the tool rises through that stock at the cutting feed";

/// The stock that a leave stays out of.
pub struct LeaveStock<'a> {
    /// The raw stock, as closed solids. Empty: the caller has none.
    pub raw: &'a [Triangle],
    /// Whether the operations ahead are PROVED to leave no metal over a ball
    /// centre: none higher than the centre, under the disc of the ball. The
    /// metal lower than that is in the ball where it stands: the cut took it.
    pub open: &'a mut dyn FnMut(Point3) -> bool,
}

/// [`contour_curve_in`] for a caller that has no stock.
pub fn contour_curve(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    p: &CurveParams,
    c: &AxisControl,
    shank: Option<&Shank>,
) -> Result<Toolpath, GenError> {
    contour_curve_in(chains, facets, p, c, shank, LeaveStock { raw: &[], open: &mut |_| false })
}

/// How the ball gets out of a cut.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Straight up from where it stands.
    Up,
    /// Back along the axis by this length, then up.
    Back(f64),
    /// No slide clears.
    Blocked,
}

/// The leaves of one path.
pub(super) struct Leave<'f, 'a> {
    r: f64,
    hop_z: f64,
    feed: f64,
    facets: &'f [Triangle],
    stock: LeaveStock<'a>,
    /// The moves that leave a cut at feed, for the link audit.
    pub(super) fed: Vec<usize>,
}

impl<'f, 'a> Leave<'f, 'a> {
    pub(super) fn new(r: f64, hop_z: f64, feed: f64, facets: &'f [Triangle], stock: LeaveStock<'a>) -> Self {
        Self { r, hop_z, feed, facets, stock, fed: Vec::new() }
    }

    /// Leave the cut that the tool is in under `pose`, up to the hop plane.
    /// Returns the height it stands at then: that plane, or the end of the
    /// slide where that is higher, so no move goes back down into the work.
    pub(super) fn lift_out(&mut self, b: &mut PathBuilder, pose: Option<[f64; 3]>) -> f64 {
        let lean = pose.filter(|a| !is_vertical(a));
        let way = lean.map_or(Way::Up, |a| self.way_out(b.at(), a));
        if let (Way::Back(l), Some(a)) = (way, lean) {
            self.push_fed(b, along(b.at(), a, l));
        }
        let at = b.at();
        let top = Point3::new(at.x, at.y, self.hop_z.max(at.z));
        if way == Way::Blocked {
            b.note_once(BLOCKED);
            self.push_fed(b, top);
        } else {
            b.push(MoveKind::Rapid, top, None);
        }
        top.z
    }

    /// A feed out of the cut. The builder drops a move of no length.
    fn push_fed(&mut self, b: &mut PathBuilder, to: Point3) {
        let at = b.moves_len();
        b.push(MoveKind::Feed, to, Some(self.feed));
        self.fed.extend(at..b.moves_len());
    }

    /// The way out from `tip` under the lean `axis`. The slide is the
    /// shortest one: geometry that the rise never comes to (a tower to the
    /// side, a plate under the cut) does not make it longer.
    fn way_out(&mut self, tip: Point3, axis: [f64; 3]) -> Way {
        // The audit refuses a point that is not finite.
        if !(tip.is_finite() && axis.iter().all(|v| v.is_finite())) {
            return Way::Up;
        }
        if self.rise_clears(tip, axis, self.facets)
            && (self.rise_clears(tip, axis, self.stock.raw) || (self.stock.open)(along(tip, axis, self.r)))
        {
            return Way::Up;
        }
        let clear = |l: f64| {
            let tip = along(tip, axis, l);
            self.rise_clears(tip, axis, self.facets) && self.rise_clears(tip, axis, self.stock.raw)
        };
        let slides = |l: f64| self.keeps_off(along(tip, axis, self.r), along(tip, axis, self.r + l), self.facets);
        let cap = self.cap(tip, axis);
        let (mut lo, mut hi) = (0.0, 0.0);
        let mut found = false;
        for _ in 0..MOST_STEPS {
            if hi >= cap {
                break;
            }
            (lo, hi) = (hi, (hi + if hi < NEAR { STEP.0 } else { STEP.1 }).min(cap));
            // A longer slide goes through the same place.
            if !slides(hi) {
                break;
            }
            if clear(hi) {
                found = true;
                break;
            }
        }
        if !found {
            return Way::Blocked;
        }
        for _ in 0..12 {
            let mid = (lo + hi) * 0.5;
            if clear(mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let more = hi + LIFT;
        Way::Back(if clear(more) && slides(more) { more } else { hi })
    }

    /// Past each vertex of the work along `axis`: no longer slide helps.
    fn cap(&self, tip: Point3, axis: [f64; 3]) -> f64 {
        let ahead = |p: Point3| (p.x - tip.x) * axis[0] + (p.y - tip.y) * axis[1] + (p.z - tip.z) * axis[2];
        let corners = self.facets.iter().chain(self.stock.raw).flat_map(|f| [f.a, f.b, f.c]);
        corners.map(ahead).filter(|s| s.is_finite()).fold(0.0, f64::max) + LIFT
    }

    /// Whether the ball stays off `mesh` while its tip rises from `tip` to
    /// the hop plane.
    fn rise_clears(&self, tip: Point3, axis: [f64; 3], mesh: &[Triangle]) -> bool {
        let top = Point3::new(tip.x, tip.y, self.hop_z.max(tip.z));
        self.keeps_off(along(tip, axis, self.r), along(top, axis, self.r), mesh)
    }

    /// Whether the ball on its way from the centre `a` to the centre `b`
    /// stays off `mesh`. The band is that of the link audit, for the stock
    /// too: the gouge tolerance of the application is 0.01 mm.
    fn keeps_off(&self, a: Point3, b: Point3, mesh: &[Triangle]) -> bool {
        let need = (self.r - (0.01 + 1e-6 * self.r)).max(0.0);
        let apart = |a: f64, b: f64, v: [f64; 3]| {
            let (lo, hi) = (a.min(b) - need, a.max(b) + need);
            v.iter().all(|v| *v < lo) || v.iter().all(|v| *v > hi)
        };
        // A distance that is not a number is not clear.
        mesh.iter().all(|f| {
            apart(a.x, b.x, [f.a.x, f.b.x, f.c.x])
                || apart(a.y, b.y, [f.a.y, f.b.y, f.c.y])
                || apart(a.z, b.z, [f.a.z, f.b.z, f.c.z])
                || seg_tri(a, b, f) >= need
        })
    }
}

/// `l` from `p` along `axis`.
fn along(p: Point3, axis: [f64; 3], l: f64) -> Point3 {
    Point3::new(p.x + axis[0] * l, p.y + axis[1] * l, p.z + axis[2] * l)
}

#[cfg(test)]
#[path = "curve_leave_tests.rs"]
mod tests;
