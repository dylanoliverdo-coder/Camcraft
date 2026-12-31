//! The pass family of Rotary Guided (#6461): the stations of one pass
//! and the azimuth offsets of all of them.
//!
//! A station at `(v, theta)` seeds its radius from the radial drop's
//! own touch (`RadialDrop::centre_radius`, #2772) and pushes the ball
//! out along its radial until every facet keeps the ball radius plus
//! the chord margin (`rotary_flow_pass::ball_center`). A station whose
//! radial meets no facet within the ball radius is AIR.
//!
//! The offsets: pass `k` is `theta = phi(v) + theta_k`. The stepover
//! is measured on the pushed-out ball centres, not on the developed
//! cylinder: from pass `k`, the next offset is the largest one before
//! which every offset's centres stand at most `step` from pass `k`'s
//! centres, measured normal to pass `k`, at EVERY station (where the
//! ground folds concavely across the passes, the flat-ground gap of
//! the cusp they leave on the part, `rotary_guided_ridge`). A scan
//! goes out in spans whose centres bend no more than the chord margin
//! off their chords, then a safeguarded secant search runs inside the
//! first bracket.
//! On a flank the offsets close up; on a body of revolution they
//! reduce to the uniform
//! `2 pi / N`: the greedy count `N` sets the division, and the uniform
//! division by `N` (or `N + 1`) is kept when it meets the stepover at
//! every station. Each row the family takes is guarded at once
//! (`rotary_guided_pass::guard_row`). Every row is read stopped short
//! of its steep end steps (#7176, `rotary_guided_stop::stop_at_steps`):
//! the spacing and the guards read only the stations a pass keeps. A spacing that cannot advance
//! past the chord tolerance is a wall across the passes, refused by
//! name. An angular band (#6466) runs the same search from the band's
//! start to its end instead of round the turn: both ends are passes,
//! and the uniform division is of the band.
//!
//! Provenance: ball-centre (CL-surface) stepover control of
//! iso-scallop finishing from public CAM literature; the adaptive
//! scan (the chord walk's midpoint test) and the secant search are
//! textbook numerics. Our own composition. No vendor
//! material consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::rotary_flow_frame::{cyl_of, station, turn_radius};
use super::rotary_flow_pass::{PUSH_CAP, PushFail, ball_center, boxes_of};
use super::rotary_flow_unwrap::Basis;
use super::rotary_guided_band::Span;
use super::rotary_guided_pass::{guard_row, on_flank, touch_reach};
use super::rotary_guided_stop::{Stop, stop_at_flanks, stop_at_shoulders, stop_at_steps};
use super::rotary_guided_ridge::gap;
use super::rotary_guided_scan::{advance, holds, reach_of};
use super::rotary_guided_twist::{KIND, Twist};

/// One pass's centres at the grid stations; `None` is air.
pub(super) type Row = Vec<Option<Point3>>;

/// The facets near one axial bin, with their boxes: the push-out and
/// the contact guard read only these (a facet farther along the axis
/// than the touch band, `touch_reach`, cannot touch a ball on
/// that station's radial).
struct Bin {
    facets: Vec<Triangle>,
    boxes: Vec<[f64; 6]>,
}

/// The station oracle of one program.
pub(super) struct Field<'a> {
    pub ax: &'a Axis,
    pub basis: &'a Basis,
    pub drop: &'a RadialDrop,
    pub twist: &'a Twist,
    pub r: f64,
    /// The chord margin every centre keeps past the ball radius.
    pub margin: f64,
    /// The axial grid stations, ascending, ends included.
    pub grid: Vec<f64>,
    bins: Vec<Bin>,
    lo: f64,
    width: f64,
}

impl<'a> Field<'a> {
    #[allow(clippy::too_many_arguments)] // one oracle's flat read
    pub(super) fn new(
        ax: &'a Axis,
        basis: &'a Basis,
        facets: &[Triangle],
        drop: &'a RadialDrop,
        twist: &'a Twist,
        r: f64,
        margin: f64,
        grid: Vec<f64>,
    ) -> Self {
        let (lo, hi) = (grid.first().copied().unwrap_or(0.0), grid.last().copied().unwrap_or(0.0));
        let width = r.max(1e-6);
        let n = (((hi - lo) / width).ceil().max(1.0) as usize).min(4096);
        let width = ((hi - lo) / n as f64).max(1e-9);
        // The guard's touch band, the widest any reader reads.
        let reach = touch_reach(r, margin) + 1e-6;
        let along = |q: Point3| (q - ax.origin).dot(ax.dir);
        let mut bins: Vec<Bin> = (0..n).map(|_| Bin { facets: Vec::new(), boxes: Vec::new() }).collect();
        for f in facets {
            let s = [along(f.a), along(f.b), along(f.c)];
            let (a, b) = (s[0].min(s[1]).min(s[2]) - reach, s[0].max(s[1]).max(s[2]) + reach);
            for (i, bin) in bins.iter_mut().enumerate() {
                let (b0, b1) = (lo + width * i as f64, lo + width * (i + 1) as f64);
                if b >= b0 && a <= b1 {
                    bin.facets.push(*f);
                }
            }
        }
        for bin in &mut bins {
            bin.boxes = boxes_of(&bin.facets);
        }
        Field { ax, basis, drop, twist, r, margin, grid, bins, lo, width }
    }

    fn bin(&self, v: f64) -> Option<&Bin> {
        let k = ((v - self.lo) / self.width).floor();
        let k = if k.is_finite() && k > 0.0 { k as usize } else { 0 };
        self.bins.get(k.min(self.bins.len().saturating_sub(1)))
    }

    /// The pushed-out ball centre at `(v, th)`, or `None` in air.
    /// Refused by name where the push-out cannot clear the part, or
    /// where the ball would cross the rotation axis.
    pub(super) fn ball(&self, v: f64, th: f64) -> Result<Option<Point3>, GenError> {
        self.reading(v, th)?
    }

    /// The station read of [`Field::ball`], with the axis crossing held
    /// apart: `Ok(Err(refusal))` where the ball would cross the axis.
    fn reading(&self, v: f64, th: f64) -> Result<Result<Option<Point3>, GenError>, GenError> {
        let Some(touch) = self.drop.centre_radius(v, th) else {
            return Ok(Ok(None));
        };
        let (b, r) = (self.basis, self.r);
        let spot = station(self.ax, b, th, v, touch.max(0.0));
        if !(touch.is_finite() && turn_radius(b, touch) > r) {
            return Ok(Err(GenError::invalid_at(
                format!(
                    "{KIND}: the ball would cross the rotation axis at axial station {v:.3} mm - \
                     the part is thinner than the ball there; use a smaller ball"
                ),
                spot,
            )));
        }
        let Some(bin) = self.bin(v) else {
            return Ok(Ok(None));
        };
        ball_center(self.ax, b, &bin.facets, &bin.boxes, th, v, touch, r, self.margin, Some(touch))
            .map(|c| Ok(Some(c)))
            .map_err(|why| {
                let msg = match why {
                    PushFail::Blocked | PushFail::Precision => format!(
                        "{KIND}: the ball cannot clear the part within {PUSH_CAP} radii of its \
                         touch at axial station {v:.3} mm - the ground is narrower than the tool \
                         there; use a smaller ball"
                    ),
                    PushFail::OutOfReach => format!(
                        "{KIND}: the {:.3} mm lateral shift puts the ball beside the part at axial \
                         station {v:.3} mm - the part's {touch:.3} mm radius plus the {r:.3} mm \
                         ball does not reach it; lower the lateral shift",
                        b.shift
                    ),
                };
                GenError::invalid_at(msg, spot)
            })
    }

    /// The facets near station `v` (the contact read).
    pub(super) fn near(&self, v: f64) -> (&[Triangle], &[[f64; 6]]) {
        self.bin(v).map_or((&[], &[]), |b| (&b.facets[..], &b.boxes[..]))
    }

    /// Pass `off`'s centres at every grid station it keeps: `None` in
    /// air and past a steep end step (#7176).
    pub(super) fn row(&self, off: f64) -> Result<Row, GenError> {
        Ok(self.row_stops(off, 0)?.0)
    }

    /// Pass `k`'s row at offset `off`, and where it stops (#7176). A
    /// station where the ball would cross the axis is left uncut past a
    /// steep step or at a bare end of the row; a kept one is refused by
    /// name, as every station was before. An end station of the kept
    /// range on the ball's flank is left uncut too (`stop_at_flanks`),
    /// and so is a station beside the wall of a shoulder inside the
    /// range (`stop_at_shoulders`, #7340).
    pub(super) fn row_stops(&self, off: f64, k: usize) -> Result<(Row, Vec<Stop>), GenError> {
        let mut row: Row = Vec::with_capacity(self.grid.len());
        let mut rho = Vec::with_capacity(self.grid.len());
        let mut crossed = Vec::new();
        let mut over = Vec::with_capacity(self.grid.len());
        let phi = self.phis();
        for (j, &v) in self.grid.iter().enumerate() {
            match self.reading(v, phi[j] + off)? {
                Ok(c) => {
                    rho.push(c.map(|c| self.rho(c)));
                    row.push(c);
                    over.push(false);
                }
                Err(e) => {
                    rho.push(None);
                    row.push(None);
                    over.push(true);
                    crossed.push((j, e));
                }
            }
        }
        let (keep, stops) = stop_at_steps(self.r, &self.grid, &phi, &rho, &over, k);
        // An end station on the flank is an end face beside the ball:
        // only the ends of the kept range are read (a few contact reads).
        let (keep, stops) =
            stop_at_flanks(&self.grid, &rho, keep, stops, k, |i| row[i].is_some_and(|c| on_flank(self, c)));
        // A shoulder inside the kept range whose wall a station meets on
        // the flank (#7340): the stations within the touch band only.
        let reach = touch_reach(self.r, self.margin);
        let (keep, stops) = stop_at_shoulders(&self.grid, &rho, keep, stops, k, self.r, reach, |i| {
            row[i].is_some_and(|c| on_flank(self, c))
        });
        if let Some((_, e)) = crossed.into_iter().find(|(j, _)| keep.contains(j)) {
            return Err(e);
        }
        let row = row.into_iter().enumerate().map(|(j, c)| if keep.contains(&j) { c } else { None }).collect();
        Ok((row, stops))
    }

    /// The twist at each grid station: the pass's turn about the axis
    /// there, less its offset.
    pub(super) fn phis(&self) -> Vec<f64> {
        self.grid.iter().map(|&v| self.twist.phi(v)).collect()
    }

    /// The radial component of a centre about the axis.
    pub(super) fn rho(&self, c: Point3) -> f64 {
        cyl_of(self.ax, self.basis, c).2.unwrap_or(0.0)
    }
}

/// The family: each pass's offset and grid row, and whether the
/// offsets are the uniform division of the turn.
pub(super) struct Family {
    pub offs: Vec<f64>,
    pub rows: Vec<Row>,
    pub uniform: bool,
}

/// The family over the offsets of `span` (the whole turn, or an angular
/// band from its start to its end, both cut, #6466) that holds `step`
/// between neighbouring passes at every station, refused by name above
/// `cap` passes or at a wall across the passes.
pub(super) fn family(f: &Field<'_>, step: f64, cap: usize, span: Span) -> Result<Family, GenError> {
    let too_many = |n: usize| {
        GenError::Invalid(format!(
            "{KIND}: the {step:.3} mm stepover asks for more than {cap} passes around the part \
             ({n} so far) - raise the stepover or the tolerance, or state a larger pass cap"
        ))
    };
    let mut offs = vec![span.from];
    let mut rows = vec![f.row(span.from)?];
    guard_row(f, &rows[0], 1)?;
    loop {
        let k = rows.len() - 1;
        let (a, th) = (&rows[k], offs[k]);
        let rest = span.to - th;
        let reach = reach_of(f, a);
        let floor = (f.margin / reach).min(rest);
        let (dx, row) = advance(f, a, th, rest, step, reach)?;
        if dx < floor {
            let probe = f.row(th + floor)?;
            let (_, j) = gap(f, a, &probe);
            let v = f.grid.get(j).copied().unwrap_or(0.0);
            let h = match (a.get(j).copied().flatten(), probe.get(j).copied().flatten()) {
                (Some(p), Some(q)) => (f.rho(q) - f.rho(p)).abs(),
                _ => 0.0,
            };
            let at = a.get(j).copied().flatten().unwrap_or(f.ax.origin);
            return Err(GenError::invalid_at(
                format!(
                    "{KIND}: the passes cannot keep the {step:.3} mm stepover after pass {} - at \
                     axial station {v:.3} mm the ground steps {h:.3} mm between neighbouring \
                     passes, a wall the radial ball cannot finish; pick an area without radial \
                     walls, or finish the walls with another operation",
                    k + 1
                ),
                at,
            ));
        }
        // The search reached the turn's end: pass 1 one turn on is the
        // next pass, within the stepover - the family closes. A band's
        // end is its last pass, taken and guarded as every other row.
        let done = th + dx >= span.to - 1e-12;
        if done && span.closed {
            break;
        }
        if rows.len() >= cap {
            return Err(too_many(rows.len() + 1));
        }
        let (at, row) = if done { (span.to, f.row(span.to)?) } else { (th + dx, row) };
        guard_row(f, &row, k + 2)?;
        offs.push(at);
        rows.push(row);
        if done {
            break;
        }
    }
    // The uniform division: kept when it holds the stepover at every
    // station, between each pass and every offset up to the next, read
    // at the scan's resolution (always on a body of revolution, where
    // every gap is one function of the offset step).
    // `n` divisions: `n` passes round a closed turn, `n + 1` across a band.
    let (w, shut) = (span.to - span.from, usize::from(!span.closed));
    let first = offs.len() - shut;
    for n in [first, first + 1] {
        if n + shut > cap {
            break;
        }
        let u: Vec<f64> = (0..n + shut).map(|k| span.from + w * k as f64 / n as f64).collect();
        let urows = u.iter().map(|&o| f.row(o)).collect::<Result<Vec<Row>, _>>()?;
        let hold = |ok: bool, k: usize| -> Result<bool, GenError> {
            Ok(ok && holds(f, &urows[k], u[k], w / n as f64, step * (1.0 + 1e-9))?)
        };
        if (0..n).try_fold(true, hold)? {
            for (k, row) in urows.iter().enumerate() {
                guard_row(f, row, k + 1)?;
            }
            return Ok(Family { offs: u, rows: urows, uniform: true });
        }
    }
    Ok(Family { offs, rows, uniform: false })
}
