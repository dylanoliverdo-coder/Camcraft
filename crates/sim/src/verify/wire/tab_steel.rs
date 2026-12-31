//! Exact tab-steel strips for a tabbed wire cut's cut-off moves (#8510).
//!
//! `whole_kerf.difference(&main_kerf)` includes two cusps that reach one
//! kerf offset (`k`) past each end of the tab steel to the wire centres
//! where the main cut stops. This module instead computes the flat-capped
//! strip of half-width `k` along each cut-off segment portion that stands
//! outside `main`'s kerf (distance `>= k` from every main segment), so
//! clearance past either end of the tab steel is never misread as loss.
//!
//! Provenance: textbook 2D line/capsule interval clipping over `geo2d`.
//! Our own code.

use super::super::kerf::Wire;
use super::super::passes::{widest, Pass};
use crate::geo2d::{Loop, Point2, Region};

/// Minimum remaining interval length (mm) along a cut-off segment before
/// it counts as a tab-steel strip.
const MIN_SPAN: f64 = 1e-6;

/// Subtract `[cut_lo, cut_hi]` from a list of disjoint sorted intervals
/// inside `[0.0, 1.0]`.
fn subtract_interval(intervals: &mut Vec<(f64, f64)>, cut_lo: f64, cut_hi: f64) {
    if !(cut_lo.is_finite() && cut_hi.is_finite()) || cut_hi <= cut_lo || cut_hi <= 0.0 || cut_lo >= 1.0 {
        return;
    }
    let mut next = Vec::with_capacity(intervals.len() + 1);
    for &(lo, hi) in intervals.iter() {
        if cut_hi <= lo || cut_lo >= hi {
            next.push((lo, hi));
        } else {
            if lo < cut_lo {
                next.push((lo, cut_lo));
            }
            if cut_hi < hi {
                next.push((cut_hi, hi));
            }
        }
    }
    *intervals = next;
}

/// Clip `[lo, hi]` to `min_v <= p0 + t * dp <= max_v`.
fn clip_linear(lo: f64, hi: f64, p0: f64, dp: f64, min_v: f64, max_v: f64) -> Option<(f64, f64)> {
    if dp.abs() <= 1e-15 {
        return (p0 >= min_v && p0 <= max_v).then_some((lo, hi));
    }
    let t1 = (min_v - p0) / dp;
    let t2 = (max_v - p0) / dp;
    let (nlo, nhi) = (lo.max(t1.min(t2)), hi.min(t1.max(t2)));
    (nlo < nhi).then_some((nlo, nhi))
}

/// Subtract the parameter interval on `a -> b` covered by a disc of
/// radius `k` centred at `q`.
fn subtract_disc(intervals: &mut Vec<(f64, f64)>, a: Point2, d: (f64, f64), l2: f64, q: Point2, k: f64) {
    let (fx, fy) = (a.x - q.x, a.y - q.y);
    let b_coeff = 2.0 * (fx * d.0 + fy * d.1);
    let c_coeff = fx * fx + fy * fy - k * k;
    let disc = b_coeff * b_coeff - 4.0 * l2 * c_coeff;
    if disc <= 0.0 {
        return;
    }
    let root = disc.sqrt();
    let inv = 0.5 / l2;
    subtract_interval(intervals, (-b_coeff - root) * inv, (-b_coeff + root) * inv);
}

/// Subtract the parameter interval on `a -> b` covered by the capsule of
/// radius `k` around main segment `c -> d`.
fn subtract_capsule(intervals: &mut Vec<(f64, f64)>, a: Point2, dab: (f64, f64), l2: f64, c: Point2, d: Point2, k: f64) {
    subtract_disc(intervals, a, dab, l2, c, k);
    subtract_disc(intervals, a, dab, l2, d, k);
    let (ex, ey) = (d.x - c.x, d.y - c.y);
    let elen = ex.hypot(ey);
    if elen <= 1e-12 {
        return;
    }
    let (etx, ety) = (ex / elen, ey / elen);
    let (enx, eny) = (-ety, etx);
    let (rx, ry) = (a.x - c.x, a.y - c.y);
    let Some((lo, hi)) = clip_linear(0.0, 1.0, rx * etx + ry * ety, dab.0 * etx + dab.1 * ety, 0.0, elen) else {
        return;
    };
    let Some((lo, hi)) = clip_linear(lo, hi, rx * enx + ry * eny, dab.0 * enx + dab.1 * eny, -k, k) else {
        return;
    };
    subtract_interval(intervals, lo, hi);
}

/// Flat-capped tab-steel strips at height `z`: for every cut-off segment
/// of `whole` after `main`'s end, take each sub-interval outside `main`'s
/// kerf of radius `k = widest(passes)` and build a rectangle of width
/// `2 * k` spanning exact endpoints `[s0, s1]`.
pub(super) fn tab_steel(main: &Wire, whole: &Wire, passes: &[Pass], z: f64) -> Result<Region, String> {
    let k = widest(passes);
    let main_pts = main.at(z);
    let whole_pts = whole.at(z);
    let start = main_pts.len().saturating_sub(1);
    let Some(cutoff_pts) = whole_pts.get(start..) else {
        return Ok(Region::empty());
    };
    let e = |err: crate::geo2d::GeoError| err.to_string();
    let mut steel = Region::empty();
    for seg in cutoff_pts.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let dab = (b.x - a.x, b.y - a.y);
        let len = dab.0.hypot(dab.1);
        if !(len.is_finite() && len > MIN_SPAN) {
            continue;
        }
        let l2 = len * len;
        let mut intervals = vec![(0.0_f64, 1.0_f64)];
        for mseg in main_pts.windows(2) {
            subtract_capsule(&mut intervals, a, dab, l2, mseg[0], mseg[1], k);
            if intervals.is_empty() {
                break;
            }
        }
        let (nx, ny) = (-dab.1 / len * k, dab.0 / len * k);
        for (t0, t1) in intervals {
            if (t1 - t0) * len <= MIN_SPAN {
                continue;
            }
            let s0 = Point2::new(a.x + t0 * dab.0, a.y + t0 * dab.1);
            let s1 = Point2::new(a.x + t1 * dab.0, a.y + t1 * dab.1);
            let quad = Loop::new(vec![
                Point2::new(s0.x - nx, s0.y - ny),
                Point2::new(s1.x - nx, s1.y - ny),
                Point2::new(s1.x + nx, s1.y + ny),
                Point2::new(s0.x + nx, s0.y + ny),
            ])
            .map_err(e)?;
            let strip = Region::new(vec![quad]).map_err(e)?;
            steel = steel.union(&strip).map_err(e)?;
        }
    }
    Ok(steel)
}
