//! #9769: where a leaning cut takes a finding of law (d7) away, and where the reading is not sure ([`super`]). Provenance: our own reading of a lattice as the cells round its points; no vendor material consulted.
//!
//! A line of the lattice stands for the metal round it, up to half a cell away.
//! A cut that covers the line alone says nothing of a thin wall beside it. So a
//! leaning cut takes a finding away only when it covers the line **and** the half
//! cell round it. Else the law keeps the finding that it has when each cut is an
//! upright disc about its tip ([`Upright::names`], the reading before #9769).
//!
//! The proof of [`Upright::sure`]. Take a point P of a shank or holder band. A line L
//! of the lattice is half a cell or less from it, and P moved flat onto L is in
//! the band grown by that half cell. The cuts less that half cell hold the moved
//! point, so the cuts hold P. For this
//!
//! - the bands grow, and the lines beside a band are read too;
//! - the flutes get smaller at their side and at their two ends, and an upright
//!   cut of this path gets smaller too;
//! - a held rapid is read as the exact sweep of its bands. In a turn the bands
//!   also grow by half the travel between two of the poses;
//! - raw stock under an overhang of the part is stock here.

use super::super::dive_proof::CutAhead;
use super::super::laws::dist2_seg;
use super::super::midpose::{self, Pose};
use super::super::rapid_stack::StandingStock;
use super::super::rapid_stack_lean_cuts::LeaningCuts;
use super::super::rapid_stack_lean_sweep::{Reading, swept_cyl_span};
use super::super::rapid_stack_lean_turn::unit;
use super::super::rest::{Cut, Rest};
use super::super::tilt_band;
use super::super::types::VerifyContext;
use super::lattice::{Lattice, Tops, cell_of};
use super::meets::{Rapid, meets};
use super::{Band, Placed, far_ends, places, withdraws};

use crate::cl::{Move, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use std::cell::OnceCell;
use std::ops::Range;

/// [`Rest::surface_before`] with each cut `round` mm smaller: a cut clears the column of
/// `q` only when it clears all that is that near to it.
fn surface_round(rest: &Rest, q: Point2, upto: usize, round: f64) -> f64 {
    let (cx, r) = (rest.cx(), rest.cx().tool.radius - round);
    let clears = |c: &&Cut| c.3 < upto && r > 0.0 && dist2_seg(q, c.0, c.1) <= r * r && rest.clears(c, q);
    rest.near(q, rest.island_threshold(q)).find(clears).map_or(f64::INFINITY, |c| c.2).min(cx.stock_top_z)
}

/// One grown band on a straight run at one pose.
struct Swept {
    ends: [Placed<'static>; 2],
    /// No height of it is lower.
    low: f64,
}

impl Swept {
    fn new((p0, p1): (Point3, Point3), a: [f64; 3], (above, r, len): Band, grow: f64) -> Option<Self> {
        let band = (above - grow, r + grow, len + 2.0 * grow);
        let col = tilt_band::lean(&a, band.0, band.1, band.2);
        let end = |tip: Point3| Placed { tip, a, band, flutes: None, c: Point2::new(tip.x + col.off.0, tip.y + col.off.1), r: col.r };
        let ends = [end(p0), end(p1)];
        let low = p0.z.min(p1.z) + col.lo - col.dip;
        let read = low.is_finite() && col.r.is_finite() && ends.iter().all(|e| e.c.x.is_finite() && e.c.y.is_finite());
        read.then_some(Self { ends, low })
    }

    /// The heights of the band on the vertical line `q`.
    fn span(&self, q: Point2) -> Option<(f64, f64)> {
        let [from, to] = &self.ends;
        let ((x0, x1), (y0, y1)) = ((from.c.x.min(to.c.x), from.c.x.max(to.c.x)), (from.c.y.min(to.c.y), from.c.y.max(to.c.y)));
        if q.x < x0 - from.r || q.x > x1 + from.r || q.y < y0 - from.r || q.y > y1 + from.r {
            return None;
        }
        let (above, r, len) = from.band;
        swept_cyl_span(from.tip, to.tip, from.a, above, above + len, r, q, Reading::Exact)
    }
}

/// The path with each of its cuts read as an upright disc, and the leaning cuts
/// less half a cell. Each is built for the first rapid that needs it.
pub(super) struct Upright<'c, 'a> {
    path: &'c Toolpath,
    poses: &'c [(Pose, Pose)],
    cx: &'c VerifyContext<'a>,
    bodies: &'c [Range<usize>],
    bands: &'c [Band],
    /// The side of a cell, for each rapid of the path.
    cell: f64,
    rest: OnceCell<Rest<'c, 'a>>,
    less: OnceCell<LeaningCuts>,
}

impl<'c, 'a> Upright<'c, 'a> {
    pub(super) fn new(path: &'c Toolpath, poses: &'c [(Pose, Pose)], cx: &'c VerifyContext<'a>, bodies: &'c [Range<usize>], bands: &'c [Band], stock: &StandingStock<'_>) -> Self {
        let cell = cell_of(stock, bands.iter().map(|b| b.1).fold(f64::INFINITY, f64::min));
        Self { path, poses, cx, bodies, bands, cell, rest: OnceCell::new(), less: OnceCell::new() }
    }

    fn rest(&self) -> &Rest<'c, 'a> {
        self.rest.get_or_init(|| Rest::new(self.path, self.cx, self.cx.gouge_tol, self.bodies))
    }

    /// The height that the discs before rapid `at` leave at `q`.
    pub(super) fn leaves(&self, q: Point2, at: usize) -> f64 {
        self.rest().surface_before(q, at)
    }

    /// Whether the law names rapid `at` when each cut, a leaning one too, is an
    /// upright disc. The proof `ahead` holds round each line, not on it alone.
    pub(super) fn names(&self, (stock, ahead): (&StandingStock<'_>, Option<&CutAhead<'_>>), rapid: &Rapid<'_>, placed: &[Placed<'_>]) -> bool {
        meets(self.rest(), &LeaningCuts::empty(), (stock, ahead), rapid, placed, false)
    }

    /// Whether rapid `at` is proved clear between the lines of the lattice too.
    /// `upright` has the upright cuts of the path alone.
    pub(super) fn sure(&self, upright: &Rest, stock: &StandingStock<'_>, at: usize) -> bool {
        let half = 0.5 * self.cell;
        let (Some(m), Some(&pose)) = (self.path.moves.get(at), self.poses.get(at)) else { return false };
        let Some(swept) = self.swept(m, pose, half) else { return false };
        let l = match Lattice::under(swept.iter().flat_map(|s| &s.ends), stock, self.cell) {
            Err(()) => return false,
            Ok(None) => return true, // beside the grid of the program ahead
            Ok(Some(l)) => l,
        };
        let cx = self.cx;
        let cuts = self.less.get_or_init(|| LeaningCuts::new(self.path, self.poses, cx, half));
        let (tops, excess) = (Tops::new(stock, &l, cx.stock_top_z), cx.model_excess.max(0.0));
        let clear = |shift: f64, ix: usize, iy: usize, top: f64| {
            if top == f64::NEG_INFINITY {
                return true; // no stock in its cells
            }
            let q = Point2::new(l.x0 + (ix as f64 + shift) * l.cell, l.y0 + (iy as f64 + shift) * l.cell);
            let stand = top.min(cx.stock_top_z).min(surface_round(upright, q, at, half));
            // The real cuts must hold the excess too, so it is on the bands alone.
            let spans = swept.iter().filter(|s| s.low - excess < stand).filter_map(|s| s.span(q)).map(|(lo, hi)| (lo - excess, hi + excess + cx.z_tol));
            stand.is_finite() && cuts.covers_bands(q, at, spans, None, 0.0, cx.z_tol, stand)
        };
        (0..=l.ny).all(|iy| (0..=l.nx).all(|ix| clear(0.5, ix, iy, tops.cell(ix, iy)) && clear(0.0, ix, iy, tops.round(ix, iy))))
    }

    /// The bands along `m`, grown so that they hold each place between two poses and
    /// `half` mm round it. `None` where one of them is no number.
    fn swept(&self, m: &Move, pose: (Pose, Pose), half: f64) -> Option<Vec<Swept>> {
        if let Some((a, run)) = withdraws(m, pose) {
            return far_ends(self.bands, run).into_iter().map(|b| Swept::new((m.from, m.from), a, b, half)).collect();
        }
        if m.arc.is_none() && midpose::change(pose.0, pose.1).is_none() {
            let a = unit(pose.1)?;
            return self.bands.iter().map(|&b| Swept::new((m.from, m.to), a, b, half)).collect();
        }
        // The rim of a band is farther from the tip than its axis.
        let reach = self.bands.iter().map(|&(above, r, len)| (above + len).hypot(r)).fold(0.0, f64::max);
        let (at, widest) = places(m, pose, reach, self.cx.gouge_tol)?;
        let grow = half + 0.5 * widest + if m.arc.is_some() { self.cx.gouge_tol.max(0.0) } else { 0.0 };
        at.iter().flat_map(|&(tip, a)| self.bands.iter().map(move |&b| Swept::new((tip, tip), a, b, grow))).collect()
    }
}
