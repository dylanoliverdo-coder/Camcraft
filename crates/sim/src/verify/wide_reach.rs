//! Law (c5), open stock under a band wider than the cutter (#9000). Law
//! (c) reads a shank or holder band only at boundary samples: the walls
//! of the region, of the stock and of the part at each cut plane. A band
//! that stands whole inside uncut stock has no wall under it, so a slot
//! one tool wide, cut deeper than the holder's bottom, was silent. This
//! law asks law (c)'s own question - does material stand over the band's
//! bottom, outside the flutes' kerf? - at rings of points inside the
//! band's disc, on the feeds that no reach law named.
//!
//! The material at a point is the LOWER of what this path left there
//! ([`Rest::surface_before`], less the part of the move already run) and
//! what the program ahead left there: each is a bound from above. Law
//! (c)'s own re-read asks the program ahead alone for the whole disc, so
//! ground that the program ahead cleared on one side of the band and this
//! path on the other keeps its hit there; here it is air on both sides.
//!
//! Domain: law (c4)'s ([`stands_down`]), feeds only, without the moves of
//! the canned cycles (law (e) reads those by their depth). A leaning band
//! is read as its cylinder, as law (c) reads it. A band wider than the
//! cutter by no more than the tolerance has no annulus to read: law
//! (c4)'s question is asked of it. The rings are samples: stock that
//! enters the disc by less than [`RIM_SAG`], or a post between the points
//! (3 mm for a D6 cutter in a D20 holder, 8 mm for D16 in D63), can be
//! missed at one point of the path; a feed along XY moves the rings on,
//! by no more than one step from point to point, on an arc too ([`stops`]).
//!
//! Provenance: the shop rule that holder and shank stay clear of standing
//! stock (machine-tool handbooks) on our own rest model; the ring count
//! is the sagitta of a circular segment. No vendor source was consulted.

use super::band_read::{Slot, on_sample};
use super::kerf_reach::{buried, left::Left, stands_down};
use super::prior::{column_ahead, past_the_stock, prior_surface};
use super::prior_bound::BlockMax;
use super::reach_points::{reach_cut, reach_points, reach_step};
use super::rest::Rest;
use super::sample_batch::{Column, band_column};
use super::solid_cap::SolidCap;
use super::types::{VerifyContext, Warning};
use super::upright::is_upright;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::stock_sim::Columns;

/// How far stock may enter the disc between two points of its rim, mm.
const RIM_SAG: f64 = 0.05;
/// The most steps from the kerf to the rim.
const MAX_RINGS: usize = 6;
/// The most parts of one chord of an arc: an absurd radius must not hang
/// the verifier.
const MAX_SPLIT: usize = 1024;

/// The program ahead's columns, with the block bound of #7104.
pub(super) struct Ahead<'p, 'd> {
    columns: &'p Columns<'d>,
    blocks: Option<BlockMax>,
    z_tol: f64,
}

impl<'p, 'd> Ahead<'p, 'd> {
    pub(super) fn of(columns: &'p Columns<'d>, z_tol: f64) -> Self {
        Self { columns, blocks: BlockMax::new(columns), z_tol }
    }

    /// Whether the band's whole disc stands over the program ahead: the
    /// reading law (c)'s acquittal makes.
    fn clears(&self, pc: Point2, rad: f64, h0: f64) -> bool {
        let over = |top: f64| h0 >= top + self.z_tol;
        if self.blocks.as_ref().and_then(|b| b.bound(self.columns, pc, rad)).is_some_and(over) {
            return true;
        }
        match prior_surface(self.columns, pc, rad) {
            Some(top) => over(top),
            None => past_the_stock(self.columns, pc, rad),
        }
    }
}

pub(super) struct Law<'r, 'c, 'a> {
    cx: &'r VerifyContext<'a>,
    rest: &'r Rest<'c, 'a>,
    path: &'r Toolpath,
    cutter: super::Cutter,
    /// `(bottom above the tip, radius, length)`, wider than the cutter.
    bands: Vec<(f64, f64, f64)>,
    /// The bands of those with no annulus outside the tolerance.
    skin: Vec<(f64, f64, f64)>,
    chord_tol: f64,
    tol: f64,
    grow: f64,
    step: f64,
    cap: Option<SolidCap<'r>>,
    /// The path is read at a copy of a pattern folder ([`super::feed_there`]):
    /// the grid ahead says where stock is, not the outline or the solid of the
    /// first place.
    there: bool,
}

/// (c5) See the module doc. `others` are the findings of the laws before:
/// a move they name for its shank, holder or sweep is left to them.
/// `prior` is asked only when a move is named on this path's own rest.
#[allow(clippy::too_many_arguments)] // the law's inputs, each owned by the engine
pub(super) fn wide_reach<'p, 'd: 'p>(
    path: &Toolpath,
    cx: &VerifyContext,
    rest: &Rest,
    chord_tol: f64,
    others: &[&[Warning]],
    prior: impl FnOnce() -> Option<&'p Columns<'d>>,
    z_tol: f64,
    warns: &mut Vec<Warning>,
) {
    if stands_down(cx) {
        return;
    }
    let Some(law) = Law::of(cx, rest, path, chord_tol, false) else { return };
    let named: std::collections::HashSet<usize> = others
        .iter()
        .flat_map(|w| w.iter())
        .filter_map(|w| match *w {
            Warning::ShankHit { at, .. } | Warning::SweepHit { at, .. } => Some(at),
            _ => None,
        })
        .collect();
    let cycles = path.cycles.iter().map(|c| c.first_move).min().unwrap_or(usize::MAX);
    let mut hits: Vec<usize> = Vec::new();
    for (i, m) in path.moves.iter().enumerate().take(cycles) {
        if !named.contains(&i) && law.meets(m, i, None) {
            hits.push(i);
        }
        if rest.law_failed() {
            return;
        }
    }
    if !hits.is_empty()
        && let Some(columns) = prior()
    {
        let ahead = Ahead::of(columns, z_tol);
        hits.retain(|&i| path.moves.get(i).is_none_or(|m| law.meets(m, i, Some(&ahead))));
    }
    warns.extend(hits.into_iter().map(|at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }));
}

impl<'r, 'c, 'a> Law<'r, 'c, 'a> {
    /// `None` for a tool with no band wider than the cutter.
    pub(super) fn of(cx: &'r VerifyContext<'a>, rest: &'r Rest<'c, 'a>, path: &'r Toolpath, chord_tol: f64, there: bool) -> Option<Self> {
        let cutter = super::Cutter::judged(cx.tool, cx.cutter);
        let r = cx.tool.radius;
        let bands: Vec<(f64, f64, f64)> =
            cutter.shank_bands().into_iter().chain(cutter.holder_bands()).filter(|b| b.2 > 0.0 && b.1 > r).collect();
        let (tol, grow) = (cx.tightened(cx.gouge_tol), cx.band_growth());
        if bands.is_empty() {
            return None;
        }
        let skin = bands.iter().copied().filter(|b| b.1 + grow - tol <= r + tol).collect();
        let narrow = bands.iter().map(|b| b.1).fold(f64::INFINITY, f64::min);
        let cap = if there { None } else { SolidCap::of(cx.cap_solids, cx.model_excess) };
        Some(Self { cx, rest, path, cutter, skin, chord_tol, tol, grow, step: reach_step(narrow, &[], RIM_SAG), cap, bands, there })
    }

    /// Whether a band of feed `m` (move `i`) meets standing material.
    pub(super) fn meets(&self, m: &Move, i: usize, ahead: Option<&Ahead>) -> bool {
        if m.kind == MoveKind::Rapid {
            return false;
        }
        let r = self.cx.tool.radius;
        let lean = m.axis.filter(|a| !is_upright(a));
        // The grid ahead comes first: over air what this path cut is not asked (#9342).
        let left = Left { rest: self.rest, path: self.path, cutter: &self.cutter, at: i, tol: self.tol };
        let stands = |q: Point2, h: f64| left.stands(q, self.lower(q, self.cx.stock_top_z, ahead), h);
        let in_stock = |q: Point2| self.in_stock(q);
        if lean.is_none() && buried(m, self.cx, &self.skin, (self.chord_tol, self.step), &stands, &in_stock) {
            return true;
        }
        let joints = reach_points(m, self.chord_tol, self.step);
        // A straight move's points are within the step already.
        let split = if m.arc.is_some() { self.step } else { f64::INFINITY };
        let (runs, tips): (Vec<usize>, Vec<(Point2, f64)>) = stops(&joints, split).unzip();
        self.bands.iter().any(|&band| {
            band_column(lean, band.0, band.1, band.2, r).is_some_and(|col| {
                runs.iter().zip(&tips).enumerate().any(|(k, (&run, &tip))| {
                    let run = joints.get(..run).unwrap_or(&joints);
                    self.meets_at(m, i, (run, tip), k + 1 == tips.len(), band, &col, lean, ahead)
                }) && !self.cap.as_ref().is_some_and(|c| c.clears(&tips, &col, self.grow))
            })
        })
    }

    /// Whether `q` stands over the stock. The region of a Slot off the
    /// stock is its own channel: the stock beside it is the outline's.
    fn in_stock(&self, q: Point2) -> bool {
        if self.there {
            return true;
        }
        match (self.cx.stock, self.cx.stock_outline) {
            (None, Some(outline)) => outline.contains(q),
            _ => self.rest.in_stock(q),
        }
    }

    /// The lower of `own` and the column the program ahead left at `q`.
    /// A column that cannot be read leaves `own`.
    fn lower(&self, q: Point2, own: f64, ahead: Option<&Ahead>) -> f64 {
        ahead.and_then(|a| column_ahead(a.columns, q)).map_or(own, |t| own.min(t))
    }

    /// What stands at `q` of `before` once move `i` has run to the tip of
    /// `at`: the joints it passed, and the tip. A straight move's prefix is
    /// [`reach_cut`]'s; an arc's is the chords between the joints and on to
    /// the tip, at the shallower Z as a ramp's span is. [`reach_cut`]
    /// clears an arc whole at each point, so a post inside its kerf, met
    /// by the band before the flutes, was air.
    fn less_run(&self, m: &Move, i: usize, at: Stop, q: Point2, before: f64) -> f64 {
        let (run, (p, z)) = at;
        if m.arc.is_none() {
            return self.rest.less_partial(q, before, reach_cut(m, i, p, z).1.as_ref().map(|c| &c[..]));
        }
        let span = m.from.z.max(z);
        let cut = |acc: f64, a: Point2, b: Point2, z: f64| self.rest.less_partial(q, acc, Some(&[(a, b, z, i)]));
        let mut left = cut(before, p, p, z);
        if let Some(last) = run.last() {
            left = cut(left, last.0, p, span);
        }
        run.windows(2).fold(left, |acc, w| match w {
            [a, b] => cut(acc, a.0, b.0, span),
            _ => acc,
        })
    }

    /// [`Self::meets`] with the tip at the stop `at`; `end`: that is the
    /// move's own end.
    #[allow(clippy::too_many_arguments)] // one reading: the move, its stop, the band, its column and pose
    fn meets_at(
        &self,
        m: &Move,
        i: usize,
        at: Stop,
        end: bool,
        band: (f64, f64, f64),
        col: &Column,
        lean: Option<[f64; 3]>,
        ahead: Option<&Ahead>,
    ) -> bool {
        let (p, z) = at.1;
        let pc = Point2::new(p.x + col.offx, p.y + col.offy);
        let rad = col.r_band + self.grow;
        // Contact within the tolerance is no meeting.
        let h0 = z + col.lo - col.dip + self.tol;
        if !(h0 < self.cx.stock_top_z && rad.is_finite() && pc.x.is_finite() && pc.y.is_finite()) {
            return false; // over the stock, or NonFinite's word
        }
        if ahead.is_some_and(|a| a.clears(pc, rad, h0 - self.tol)) {
            return false;
        }
        // At its end the move is one of the completed ones.
        let upto = if end { i + 1 } else { i };
        // The kerf, a hair outside the tolerance.
        let kerf = self.cx.tool.radius + self.tol + 1e-6;
        let inner = if lean.is_none() { kerf } else { 0.0 };
        rings(pc, inner, rad - self.tol, self.cx.tool.radius).any(|q| {
            let (dx, dy) = (q.x - p.x, q.y - p.y);
            if dx * dx + dy * dy < (kerf - 1e-7).powi(2) || !self.in_stock(q) {
                return false;
            }
            // At a copy almost each point is over air, and the grid says it in one look (#9342).
            if self.there && self.lower(q, f64::INFINITY, ahead) <= h0 {
                return false;
            }
            let own = self.rest.surface_before(q, upto);
            if own <= h0 {
                return false;
            }
            // The run is read last: an arc's costs one look at each chord.
            let left = self.lower(q, own, ahead);
            if left <= h0 {
                return false;
            }
            let surface = if end { left } else { self.less_run(m, i, at, q, left) };
            if surface <= h0 {
                return false;
            }
            // An axis with no direction is law (c)'s to name (#5645).
            matches!(on_sample(Slot::Open, lean, Some(band), self.grow, dx, dy, h0, surface, false), Slot::Stock | Slot::Part)
        })
    }
}

/// Where a move is read: the joints it passed, and the tip.
type Stop<'p> = (&'p [(Point2, f64)], (Point2, f64));

/// The stops along `joints`: each joint, and between two of them points no
/// further apart than `step`, on the chord with Z in proportion. The chord
/// joints of an arc follow its radius (6 mm apart at R 500), so a thin
/// post went from ahead of the band to cut between two of them. The count
/// with each stop is that of the joints passed before it. A length or a
/// step that is not finite, or no step, gives the joints alone.
fn stops(joints: &[(Point2, f64)], step: f64) -> impl Iterator<Item = (usize, (Point2, f64))> + '_ {
    joints.iter().enumerate().flat_map(move |(k, &(b, zb))| {
        let (a, za) = k.checked_sub(1).and_then(|j| joints.get(j)).copied().unwrap_or((b, zb));
        let spans = (b.x - a.x).hypot(b.y - a.y) / step;
        // The cast saturates; the clamp bounds it.
        let n = if spans.is_finite() { (spans.ceil() as usize).clamp(1, MAX_SPLIT) } else { 1 };
        (1..=n).map(move |j| {
            if j == n {
                return (k, (b, zb));
            }
            let t = j as f64 / n as f64;
            (k, (Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t), za + (zb - za) * t))
        })
    })
}

/// Points on rings from radius `inner` to `outer` about `c`, the rim
/// first, no more than `gap` apart in radius up to [`MAX_RINGS`] steps;
/// none when `outer` is not past `inner`. A ring's points stand so near
/// that a straight edge enters it by at most [`RIM_SAG`] unseen.
fn rings(c: Point2, inner: f64, outer: f64, gap: f64) -> impl Iterator<Item = Point2> {
    let width = outer - inner;
    let count = if width > 0.0 && width.is_finite() {
        // The cast saturates; the clamp bounds it.
        1 + ((width / gap.max(1e-3)).ceil() as usize).clamp(1, MAX_RINGS)
    } else {
        0
    };
    (0..count).flat_map(move |k| {
        let rad = outer - width * k as f64 / (count - 1).max(1) as f64;
        let half = (1.0 - RIM_SAG / rad.max(RIM_SAG)).clamp(-1.0, 1.0).acos();
        let n = ((std::f64::consts::PI / half.max(1e-3)).ceil() as usize).clamp(8, 96);
        (0..n).map(move |j| {
            let t = std::f64::consts::TAU * j as f64 / n as f64;
            Point2::new(c.x + rad * t.cos(), c.y + rad * t.sin())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stops_stand_within_the_step_and_keep_each_joint() {
        let at = |x: f64, z: f64| (Point2::new(x, 0.0), z);
        let joints = [at(0.0, 10.0), at(6.0, 4.0), at(6.5, 4.0)];
        let got: Vec<_> = stops(&joints, 1.0).collect();
        assert_eq!(got.len(), 8, "{got:?}");
        assert_eq!((got[0], got[6], got[7]), ((0, joints[0]), (1, joints[1]), (2, joints[2])));
        for w in got.windows(2) {
            assert!(w[1].1.0.x - w[0].1.0.x <= 1.0 + 1e-12, "{w:?}");
        }
        // Z rides the chord, and the part of a chord counts its own start only.
        assert!(got[1..6].iter().all(|&(k, (p, z))| k == 1 && (z - (10.0 - p.x)).abs() < 1e-12), "{got:?}");
        for step in [f64::INFINITY, f64::NAN, 0.0] {
            assert_eq!(stops(&joints, step).map(|s| s.1).collect::<Vec<_>>(), joints, "step {step}");
        }
        assert_eq!(stops(&[at(0.0, 0.0), at(1.0e300, 0.0)], 1.0).count(), 1 + MAX_SPLIT);
        assert_eq!(stops(&[], 1.0).count(), 0);
    }

    #[test]
    fn the_rings_fill_the_annulus_and_a_bad_one_is_empty() {
        let c = Point2::new(3.0, -2.0);
        let pts: Vec<Point2> = rings(c, 3.0, 10.0, 3.0).collect();
        let rho = |q: &Point2| (q.x - c.x).hypot(q.y - c.y);
        assert!(pts.iter().all(|q| rho(q) > 3.0 - 1e-9 && rho(q) < 10.0 + 1e-9), "{pts:?}");
        assert!((rho(&pts[0]) - 10.0).abs() < 1e-9, "the rim first");
        // On the rim a straight edge enters by at most the sag between two points.
        let rim = pts.iter().filter(|q| rho(q) > 10.0 - 1e-6).count();
        assert!(10.0 * (1.0 - (std::f64::consts::PI / rim as f64).cos()) <= RIM_SAG + 1e-9, "{rim}");
        assert_eq!(rings(c, 3.0, 3.0, 3.0).count(), 0);
        assert_eq!(rings(c, 3.0, f64::NAN, 3.0).count(), 0);
        assert_eq!(rings(c, 3.0, f64::INFINITY, 3.0).count(), 0);
        assert!(rings(c, 0.0, 500.0, f64::NAN).count() <= 96 * (MAX_RINGS + 1));
    }
}
