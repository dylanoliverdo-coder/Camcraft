//! #8995: whole-model contour tabs under the bands above. Where a band
//! boundary is inside the tab height, a ring that goes on in a deeper band
//! was cut at tabbed levels before, so the tabs of the band above stand in
//! its way at their full height. A cut of the deeper band through one of
//! them, or a lead beside it, is deeper than one stepdown. So near a tab of
//! a band above ([`keep_in`]) a deeper ring is cut only where that band cut
//! too, and a ring that a band above began has no level of its own to keep
//! its leads by ([`own_first`]). Provenance: our own rule from the axial
//! depth of cut, point-to-segment distance; no vendor material.

use crate::geo2d::Point2;

use super::contour::PreparedBand;
use super::contour_params::ContourParams;
use super::contour_whole_fence::Planned;
use super::ring::Ring;
use super::tab_band::{Lines, ON_CUT, arcs_where, band_fits, legal_of, seated, windows};
use super::tab_bridge::{SLACK, TabFit, at_seat, held};

const SAME_LEVEL: f64 = 1e-6;

/// What a band above left: its highest level, the cuts of its tabbed levels
/// (tool centre lines, no leads) and the lines between them, where it stands.
#[derive(Clone)]
pub(super) struct BandAbove {
    top: f64,
    cuts: Vec<Vec<Point2>>,
    stands: Vec<Vec<Point2>>,
}

impl BandAbove {
    fn of(pl: &Planned, p: &ContourParams) -> Self {
        let legal = legal_of(&pl.band, p);
        let (levels, fits) = band_fits(&pl.band, &pl.lad, pl.pick, p, &legal);
        let top = pl.lad.per_ring.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut out = Self { top, cuts: Vec::new(), stands: Vec::new() };
        for (li, ring) in seated(&pl.band.loops, pl.pick, p, &legal).iter().enumerate() {
            let Some(fit) = fits.get(&li).filter(|_| levels.get(li).is_some_and(|v| !v.is_empty())) else { continue };
            if fit.keeps.is_empty() {
                out.stands.push(ring.arc_between(0.0, ring.len)); // held whole
                continue;
            }
            out.cuts.extend(fit.keeps.iter().map(|&(a, b)| ring.arc_between(a, b)));
            out.stands.extend(windows(ring, &fit.keeps).into_iter().map(|(a, b)| ring.arc_between(a, b)));
        }
        out
    }
}

/// Gives each planned band what the bands above it left, from the top down:
/// the fit of a band reads the bands above it.
pub(super) fn stand_over(planned: &mut [Planned], p: &ContourParams) {
    let mut above: Vec<BandAbove> = Vec::new();
    for pl in planned {
        pl.band.above = above.clone();
        above.push(BandAbove::of(pl, p));
    }
}

/// True when the first level `rz` of a ring is tabbed and no band above cut
/// a higher one: each level of the ring then cuts its leads one stepdown
/// deeper (#8369). A ring that a band above began has whole levels there.
pub(super) fn own_first(band: &PreparedBand, rz: &[f64], is_tabbed: impl Fn(f64) -> bool) -> bool {
    rz.first().is_some_and(|&z| is_tabbed(z) && !band.above.iter().any(|a| a.top > z + SAME_LEVEL))
}

/// Takes out of the keeps of `ring` each arc whose cutter disc can reach a
/// tab of a band above (nearer than the tool diameter to its line), but for
/// the arcs which that band cut itself. A ring that keeps nothing stands
/// whole under the tab top, by name.
pub(super) fn keep_in(ring: &Ring, fit: &mut TabFit, above: &[BandAbove], p: &ContourParams) {
    let d = p.tool_diameter;
    if fit.keeps.is_empty() || !(ring.len > 0.0 && ring.len.is_finite()) || above.iter().all(|a| a.stands.is_empty()) {
        return;
    }
    // A NaN distance reads as not near a tab: poly_dist drops a NaN (it
    // starts at infinity and uses f64::min) and gives infinity. No input
    // reaches here with one: the guard above returns for a ring length
    // that is not finite; the check in the rule stays a guard.
    let bands: Vec<(Lines, Lines)> = above.iter().map(|a| (Lines::new(&a.stands, d), Lines::new(&a.cuts, ON_CUT))).collect();
    let hit = |q: Point2| bands.iter().any(|(stands, cuts)| stands.any(q, |g| g.is_nan() || g < d - SLACK) && !cuts.any(q, |g| g <= ON_CUT));
    let forced = arcs_where(ring, ON_CUT, hit);
    if forced.is_empty() {
        return;
    }
    let ws: Vec<(f64, f64)> = windows(ring, &fit.keeps).into_iter().chain(forced).collect();
    let keeps = ring.keeps_from_windows(&ws);
    if keeps.is_empty() {
        *fit = held(p, "every cut of this loop at the tabbed levels runs through a tab of the band above".into());
        return;
    }
    fit.keeps = keeps;
}

/// Lines `fit` up under the bands above when a band above began the ring. A
/// picked start that a tab of a band above moved is named.
pub(super) fn fit_under(band: &PreparedBand, rz: &[f64], ring: &Ring, fit: &mut TabFit, picked: bool, p: &ContourParams, is_tabbed: impl Fn(f64) -> bool) {
    if !rz.first().is_some_and(|&z| is_tabbed(z)) || own_first(band, rz, &is_tabbed) {
        return;
    }
    let at_pick = |f: &TabFit| f.keeps.first().is_some_and(|&k| at_seat(ring, k));
    let was = picked && at_pick(fit);
    keep_in(ring, fit, &band.above, p);
    if let Some(k) = fit.keeps.first().copied().filter(|_| was && !at_pick(fit)) {
        let (a, b) = (ring.at(0.0), ring.at(k.0));
        fit.notes.push(format!(
            "tabs: the start point ({:.3}, {:.3}) is beside a tab of the band above; the tabbed levels \
             start at ({:.3}, {:.3}) instead, so that no cut goes through that tab",
            a.x, a.y, b.x, b.y
        ));
    }
}

#[cfg(test)]
#[path = "tab_above_tests.rs"]
mod tests;
