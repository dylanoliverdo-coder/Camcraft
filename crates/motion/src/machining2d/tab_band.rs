//! #2562: whole-model contour tabs across a band boundary. Each band of a
//! whole-model contour (#2460) fits the tab windows of its own rings. A
//! deeper band's ring is the outer one (its outline is the silhouette of
//! all above it), so its tabs hold the part. Where a band boundary is
//! inside the tab height, a ring of a band above is cut at tabbed levels
//! too; where it runs nearer than the tool diameter to a deeper ring's tab,
//! its kerf takes the tab down to the boundary. Each ring of a band above
//! therefore gets windows lined up on the tab cores of the bands below:
//! its cuts (walk and leads) keep a tool diameter off each core, so the
//! cutter disc stays a tool radius off it and the tab keeps its height.
//! A ring that cannot keep off stands whole under the tab top, by name.
//! Plane geometry, segment-to-segment distance; our own code.

use std::collections::HashMap;

use crate::geo2d::{Loop, Point2};

use super::contour::PreparedBand;
use super::contour_depth::Ladder;
use super::contour_params::{ContourParams, Side};
use super::contour_start::seat;
use super::contour_whole_fence::Planned;
use super::fillet::Legal;
use super::ring::{Ring, walked};
use super::tab_bridge::{Cut, SLACK, TabFit, at_seat, held, poly_dist, tab_cuts};
use super::tab_clear::fit_loops;

/// Rounds of growth before a ring is named as not keeping off.
const ROUNDS: usize = 64;
/// How far (mm) a point may stand off a cut of another band and still be on
/// it: two slices of one wall tessellate apart by the arc sag. It is the
/// strip that `contour_whole_reach` reads as no new material.
pub(super) const ON_CUT: f64 = 0.05;

fn is_tabbed(p: &ContourParams, z: f64) -> bool {
    p.tab_count > 0 && z < p.bottom_z + p.tab_height
}

/// The lead room of `band`, as `emit_band` reads it.
pub(super) fn legal_of<'a>(band: &'a PreparedBand, p: &ContourParams) -> Legal<'a> {
    let inside = p.side == Side::Inside;
    Legal { region: band.room.as_ref().unwrap_or(&band.center), inside, air_left: Some(p.climb) }
}

/// Each ring of `loops` seated as its tabbed levels walk it (`tab_clear::fit_loops`).
pub(super) fn seated(loops: &[Loop], pick: Option<(usize, Point2)>, p: &ContourParams, legal: &Legal) -> Vec<Ring> {
    let mut scratch = Vec::new();
    loops
        .iter()
        .enumerate()
        .map(|(li, l)| {
            let (pts, _) = super::tab_round::ring(walked(l.points(), p.climb == legal.inside, legal.inside), p, legal);
            let picked = pick.filter(|&(pi, _)| pi == li).map(|(_, q)| q);
            Ring::new(seat(pts, picked, true, false, p, legal, &mut scratch))
        })
        .collect()
}

/// The tabbed levels (`f64::to_bits`) each ring of `band` is cut at.
fn tab_levels(band: &PreparedBand, lad: &Ladder, p: &ContourParams) -> Vec<Vec<u64>> {
    (0..band.loops.len()).map(|li| lad.ring(li).iter().filter(|&&z| is_tabbed(p, z)).map(|z| z.to_bits()).collect()).collect()
}

/// The tab windows of every ring of a band (`tab_clear::fit_loops`), each
/// ring's cuts kept off the tab cores of the bands below (`band.below`)
/// and out of the tabs of the bands above (`tab_above`, #8995), and the
/// tabbed levels of each ring.
pub(super) fn band_fits(
    band: &PreparedBand,
    lad: &Ladder,
    pick: Option<(usize, Point2)>,
    p: &ContourParams,
    legal: &Legal,
) -> (Vec<Vec<u64>>, HashMap<usize, TabFit>) {
    let levels = tab_levels(band, lad, p);
    let mut fits = fit_loops(&band.loops, &levels, pick, p, legal);
    if !(band.below.is_empty() && band.above.is_empty() || fits.is_empty()) {
        let rings = seated(&band.loops, pick, p, legal);
        for (&li, fit) in fits.iter_mut() {
            let (Some(ring), Some(lv)) = (rings.get(li), levels.get(li)) else { continue };
            if !lv.is_empty() {
                let picked = pick.is_some_and(|(pi, _)| pi == li);
                // #8995: a ring that goes on below takes the windows it has there.
                let (on, off): (Vec<&TabsBelow>, Vec<&TabsBelow>) = band.below.iter().partition(|t| t.goes_on(ring, p));
                on.iter().for_each(|t| t.line_up(ring, fit, p));
                let cores: Vec<Vec<Point2>> = off.iter().flat_map(|t| t.cores.iter().cloned()).collect();
                if !cores.is_empty() {
                    keep_off(ring, fit, &cores, picked, p, legal);
                }
                super::tab_above::fit_under(band, lad.ring(li), ring, fit, picked, p, |z| is_tabbed(p, z));
                #[cfg(test)]
                reach_tests::probe(ring, fit, &off, p, legal);
            }
        }
    }
    (levels, fits)
}

/// Gives each planned band the tab cores of the bands below it, then the
/// tabs that the bands above it left. The rooms must be set: the fit reads
/// them, as the emit does.
pub(super) fn line_up(planned: &mut [Planned], p: &ContourParams) {
    if p.tab_count == 0 || planned.len() < 2 {
        return;
    }
    let tabs: Vec<Vec<TabsBelow>> = planned.iter().map(|pl| band_tabs(pl, p)).collect();
    for (i, pl) in planned.iter_mut().enumerate() {
        pl.band.below = tabs.iter().skip(i + 1).flatten().cloned().collect();
    }
    super::tab_above::stand_over(planned, p); // #8995
}

/// The tabs of one ring of a band below, as first fitted, on its
/// tool-centre line: the cuts, the windows between them, and the core of
/// each tab (its window less a tool radius at each end: the cut's own disc
/// reaches that far).
#[derive(Clone)]
pub(super) struct TabsBelow {
    line: Vec<Point2>,
    cuts: Vec<Vec<Point2>>,
    stands: Vec<Vec<Point2>>,
    cores: Vec<Vec<Point2>>,
}

impl TabsBelow {
    /// True when `ring` runs on this ring's line all the way round: one wall
    /// that two bands cut. Read at its vertices and at each half tool radius.
    fn goes_on(&self, ring: &Ring, p: &ContourParams) -> bool {
        let n = ((ring.len / (p.tool_diameter * 0.25)).ceil() as usize).clamp(8, 20_000);
        let line = Lines::new(std::iter::once(&self.line), ON_CUT);
        let on = |q: Point2| line.any(q, |g| g <= ON_CUT);
        ring.pts.iter().all(|&q| on(q)) && (0..n).all(|k| on(ring.at(k as f64 * ring.len / n as f64)))
    }

    /// Takes the windows of this ring out of the keeps of `ring`, which runs
    /// on the same line. The two bands then leave one tab of one width. A
    /// ring with no cut left stands whole under the tab top, by name.
    fn line_up(&self, ring: &Ring, fit: &mut TabFit, p: &ContourParams) {
        if fit.keeps.is_empty() {
            return;
        }
        let (stands, cuts) = (Lines::new(&self.stands, ON_CUT), Lines::new(&self.cuts, ON_CUT));
        let on = |g: f64| g <= ON_CUT;
        let forced = arcs_where(ring, ON_CUT, |q| stands.any(q, on) && !cuts.any(q, on));
        if forced.is_empty() {
            return;
        }
        let ws: Vec<(f64, f64)> = windows(ring, &fit.keeps).into_iter().chain(forced).collect();
        let keeps = ring.keeps_from_windows(&ws);
        if keeps.is_empty() {
            *fit = held(p, "the tabs of this loop and of the band below on the same wall leave no cut between them".into());
        } else {
            fit.keeps = keeps;
        }
    }
}

/// The tabs of each ring of a band that is cut under the tab top.
fn band_tabs(pl: &Planned, p: &ContourParams) -> Vec<TabsBelow> {
    let legal = legal_of(&pl.band, p);
    let levels = tab_levels(&pl.band, &pl.lad, p);
    let fits = fit_loops(&pl.band.loops, &levels, pl.pick, p, &legal);
    if fits.is_empty() {
        return Vec::new();
    }
    let rings = seated(&pl.band.loops, pl.pick, p, &legal);
    let r = p.tool_diameter * 0.5;
    let mut out = Vec::new();
    for (li, ring) in rings.iter().enumerate() {
        let Some(fit) = fits.get(&li).filter(|_| levels.get(li).is_some_and(|v| !v.is_empty())) else { continue };
        if fit.keeps.is_empty() {
            // #9257: a ring held whole stands whole under the tab top, as BandAbove::of does.
            // Its whole line is also a core, so a ring of the band above that lies near
            // this one lines its keeps up away from the wall (#9944 review).
            let line = ring.arc_between(0.0, ring.len);
            out.push(TabsBelow { line: line.clone(), cuts: Vec::new(), stands: vec![line.clone()], cores: vec![line] });
            continue;
        }
        let ws = windows(ring, &fit.keeps);
        let arcs = |ks: &[(f64, f64)], cut: f64| -> Vec<Vec<Point2>> {
            ks.iter().filter(|&&(a, b)| b - a > 2.0 * cut).map(|&(a, b)| ring.arc_between(a + cut, b - cut)).collect()
        };
        out.push(TabsBelow { line: ring.arc_between(0.0, ring.len), cuts: arcs(&fit.keeps, 0.0), stands: arcs(&ws, 0.0), cores: arcs(&ws, r) });
    }
    out
}

/// The windows between `keeps` on `ring` (arc position from, to; `to`
/// may pass the ring's length).
pub(super) fn windows(ring: &Ring, keeps: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let l = ring.len;
    let mut ks: Vec<(f64, f64)> = keeps.to_vec();
    ks.sort_by(|x, y| x.0.rem_euclid(l).total_cmp(&y.0.rem_euclid(l)));
    let m = ks.len();
    (0..m)
        .filter_map(|j| {
            let end = ks[j].1;
            let gap = (ks[(j + 1) % m].0 - end).rem_euclid(l);
            (gap > 0.0 && (m > 1 || ks[j].1 - ks[j].0 < l)).then_some((end, end + gap))
        })
        .collect()
}

/// The arc intervals of `ring` whose points come nearer than `reach` to a
/// core, each widened by one sample step.
fn near_cores(ring: &Ring, cores: &[Vec<Point2>], reach: f64) -> Vec<(f64, f64)> {
    let cores = Lines::new(cores, reach);
    // A NaN distance is not clear: it reads as near.
    arcs_where(ring, 0.0, |q| cores.any(q, |g| g.is_nan() || g < reach))
}

/// The segments of one piece of [`Lines`].
const PIECE: usize = 16;

/// Lines in pieces of [`PIECE`] segments, each with its box grown by a
/// reach: a point outside a box is not within the reach of its piece (a long
/// ring stays cheap).
pub(super) struct Lines<'a>(Vec<(&'a [Point2], [f64; 4])>);

impl<'a> Lines<'a> {
    pub(super) fn new(lines: impl IntoIterator<Item = &'a Vec<Point2>>, reach: f64) -> Self {
        // Two pieces share the vertex between them: no segment is lost.
        let pieces = |l: &'a Vec<Point2>| {
            (0..l.len().saturating_sub(1).max(1)).step_by(PIECE).filter_map(move |i| l.get(i..(i + PIECE + 1).min(l.len())))
        };
        let grown = |l: &'a [Point2]| {
            let b = l.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| {
                [b[0].min(q.x - reach), b[1].min(q.y - reach), b[2].max(q.x + reach), b[3].max(q.y + reach)]
            });
            (l, b)
        };
        Self(lines.into_iter().flat_map(pieces).map(grown).collect())
    }

    /// True when the distance from `q` to a piece whose box holds it is `ok`.
    pub(super) fn any(&self, q: Point2, ok: impl Fn(f64) -> bool) -> bool {
        self.0.iter().any(|(l, b)| !(q.x < b[0] || q.x > b[2] || q.y < b[1] || q.y > b[3]) && ok(poly_dist(&[q], l)))
    }
}

/// The arc intervals of `ring` whose points `hit`, sampled at most 0.05 mm
/// apart, each widened by one sample step and by `more` at both ends.
pub(super) fn arcs_where(ring: &Ring, more: f64, hit: impl Fn(Point2) -> bool) -> Vec<(f64, f64)> {
    let l = ring.len;
    let steps = ((l / 0.05).ceil() as usize).clamp(64, 200_000);
    let h = l / steps as f64;
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut open: Option<f64> = None;
    for k in 0..=steps {
        let s = k as f64 * h;
        match (hit(ring.at(s)), open) {
            (true, None) => open = Some(s - h - more),
            (false, Some(a)) => {
                out.push((a, s + more));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(a) = open {
        out.push((a, l + h + more));
    }
    out
}

/// Lines the windows of `ring` up on `cores`: its keeps lose every arc
/// whose cut (walk and leads) comes nearer than a tool diameter to a
/// core, grown until none does. A ring that keeps nothing, or that never
/// keeps off, stands whole under the tab top with a `tabs:` note; a picked
/// start that falls in a window is named.
fn keep_off(ring: &Ring, fit: &mut TabFit, cores: &[Vec<Point2>], picked: bool, p: &ContourParams, legal: &Legal) {
    keep_off_in(ring, fit, cores, picked, p, legal, ROUNDS);
}

fn keep_off_in(ring: &Ring, fit: &mut TabFit, cores: &[Vec<Point2>], picked: bool, p: &ContourParams, legal: &Legal, rounds: usize) {
    let d = p.tool_diameter;
    if fit.keeps.is_empty() || !(ring.len > 0.0 && ring.len.is_finite()) || !(d > 0.0 && d.is_finite()) {
        return;
    }
    let own = windows(ring, &fit.keeps);
    let mut reach = d;
    let mut worst = None;
    for _ in 0..rounds {
        let forced = near_cores(ring, cores, reach);
        let ws: Vec<(f64, f64)> = own.iter().chain(&forced).copied().collect();
        let keeps = if forced.is_empty() { fit.keeps.clone() } else { ring.keeps_from_windows(&ws) };
        let Some(gap) = nearest(ring, &keeps, cores, p, legal) else {
            *fit = held(p, "every cut of this loop at the tabbed levels runs into the tab of the band below".into());
            return;
        };
        if gap.0 >= d - SLACK {
            if picked && fit.keeps.first().is_some_and(|&k| at_seat(ring, k)) && keeps.first().is_some_and(|&k| !at_seat(ring, k)) {
                let (a, b) = (ring.at(0.0), keeps.first().map_or(ring.at(0.0), |k| ring.at(k.0)));
                fit.notes.push(format!(
                    "tabs: the start point ({:.3}, {:.3}) is beside a tab of the band below; the tabbed levels \
                     start at ({:.3}, {:.3}) instead, so that tab keeps its height",
                    a.x, a.y, b.x, b.y
                ));
            }
            fit.keeps = keeps;
            return;
        }
        worst = Some(gap.1);
        reach += (d - gap.0).max(d * 0.01);
    }
    let at = worst.map(|q| format!(" near ({:.3}, {:.3})", q.x, q.y)).unwrap_or_default();
    *fit = held(p, format!("this loop's cuts cannot keep a tool diameter off the tab of the band below{at}"));
}

/// The nearest approach of the cuts of `keeps` (lead-in, walk, lead-out)
/// to a core, and where; `None` when no keep cuts anything.
fn nearest(ring: &Ring, keeps: &[(f64, f64)], cores: &[Vec<Point2>], p: &ContourParams, legal: &Legal) -> Option<(f64, Point2)> {
    let cuts: Vec<Cut> = tab_cuts(ring, keeps, p, legal).into_iter().map(|(_, c)| c).collect();
    if cuts.is_empty() {
        return None;
    }
    let mut best = (f64::INFINITY, ring.at(0.0));
    for c in &cuts {
        for core in cores {
            for part in [&c.lead_in, &c.walk, &c.lead_out] {
                let g = poly_dist(part, core);
                // A NaN distance is not clear: it reads as a touch.
                let g = if g.is_nan() { 0.0 } else { g };
                if g < best.0 {
                    best = (g, core[core.len() / 2]);
                }
            }
        }
    }
    Some(best)
}

#[cfg(test)]
#[path = "tab_band_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tab_band_reach_tests.rs"]
mod reach_tests;
