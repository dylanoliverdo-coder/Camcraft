//! Issue #2121: law (d)'s traverses at the clearance plane re-read against the stock the setup's earlier operations left standing (the re-machining rest grid) - our own reading of the shop rule "never traverse through uncut stock" on the dexel model; no vendor material consulted.
//!
//! Since #2121 the column law judges a lateral rapid AT (or above) the
//! clearance plane like one under it: a plane set inside the stock is no
//! promise of air. The column it reads is `min(this op's own cuts before
//! the rapid, the stock top)` - the raw block, wherever this operation
//! has not cut. A clearance plane under the raw stock top is still legal
//! where the program ahead faced the stock down first, so a traverse
//! conviction is re-read here against the prior grid, the way
//! [`super::acquit_by_prior`] re-reads a dive.
//!
//! Only removes a conviction, and only for an upright lateral rapid that
//! rides at or above the clearance plane (a rapid UNDER the plane keeps
//! every conviction, as before #2121: [`super::acquit_by_prior`]'s
//! "a lateral conviction is never re-read"), unless the op asks for it with
//! [`Traverse::under_plane`] (#5766: an upright drill's hole-to-hole rapid
//! at its R plane). The rapid is read level at
//! its low end over the whole capsule its footprint sweeps:
//!
//! - every prior column whose centre lies within the tool radius plus
//!   one cell diagonal of the rapid's plan trace must stand at or under
//!   the tip (less `z_tol`). `cut_chord` lowers a whole column when the
//!   disc covers its centre, so stock can stand up to one cell diagonal
//!   from the nearest uncut centre (#5873). That pad still covers a
//!   capsule that meets no centre (#2121). Off the grid is outside the
//!   stock (air). No pad sees a ridge or a turned corner that stands
//!   between two lowered centres (#6224): the caller passes the SURE
//!   grid ([`crate::stock_sim::simulate_sure`]), whose every column bounds its
//!   whole cell from above;
//! - each shank and holder band wider than the cutter ([`wide_bands`]) must
//!   clear the prior columns and the part under its own capsule at its own
//!   height over the tip (#8959): a trench as wide as the cutter is air for
//!   the tip and stock for a holder that rides below the walls' top. A
//!   traverse that only a band holds is named [`Warning::ShankHit`], the
//!   word law (c) gives a feed there;
//! - a column whose height is not a number is unknown: the raw stock;
//! - the PART must stand under the tip too, by the highest vertex of any
//!   facet whose plan comes within the tool radius of the trace
//!   ([`super::stock_top`]'s bound, grown and lifted by the model excess
//!   `e`). The grid is the stock's; a part reaching out of its stock is
//!   never air because the grid is silent about it - the solid law's
//!   conviction of the same rapid shares the warning and must not be
//!   acquitted with the column's. The part test reads the facets, not
//!   the grid, so a part wholly off the grid keeps the conviction in
//!   every mode the re-read judges (#2153).
//!
//! Fails closed: a non-finite number anywhere, a posed rapid, a mode
//! whose rapids the vertical column does not judge, or a capsule over
//! more than [`MAX_CELLS`] columns keeps the conviction.

use super::laws::dist2_seg;
use super::probe::Cutter;
use super::stock_top::top_within;
use super::traverse_solids::top_over;
use super::types::{Mode, Warning};
use super::upright::is_upright;

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::stock_sim::Columns;
use crate::tools::ToolGeom;

/// The most prior columns one traverse is read over; past it the rapid
/// keeps its conviction rather than being read at a thinned lattice.
const MAX_CELLS: f64 = 16_000_000.0;

/// What a traverse is re-read against, beside the prior grid.
#[derive(Clone, Copy, Debug)]
pub struct Traverse<'a> {
    /// The op's own material (its part), in the path's frame.
    pub part: &'a [Triangle],
    /// The tool's cutting radius.
    pub tool_r: f64,
    /// The op's clearance plane: only rapids at or above it are re-read
    /// (unless `under_plane`, #5766).
    pub clearance_z: f64,
    pub z_tol: f64,
    /// The op's model excess (#864/#904): the part may stand that much
    /// outside its facets.
    pub excess: f64,
    /// #5766: also re-read a lateral rapid UNDER the clearance plane (a
    /// drill's hole-to-hole rapid at its R plane). The prior grid bounds
    /// the stock from above - this op's own cuts only lower it - so an
    /// acquittal read here is as safe as one at the plane.
    pub under_plane: bool,
    /// The bands of the tool stack wider than the cutter ([`wide_bands`],
    /// #8959), grown by `excess`.
    pub bands: &'a [WideBand],
}

/// A shank or holder band wider than the cutter: `(height of its bottom
/// over the tip, radius)`.
pub type WideBand = (f64, f64);

/// The shank and holder bands of `tool` that are wider than its cutter,
/// each radius grown by the model `excess`: the stack law (c) judges
/// ([`Cutter::judged`]), its drawn neck and holder body included. A band
/// that is not wider is under the cutter's own reading. A radius, height
/// or length that is not a number stays in the list, and no reading of it
/// clears a rapid.
#[must_use]
pub fn wide_bands(tool: &ToolGeom, cutter: Option<Cutter>, excess: f64) -> Vec<WideBand> {
    let judged = Cutter::judged(tool, cutter);
    let (r, e) = (tool.radius, excess.max(0.0));
    let wide = |&(_, br, len): &(f64, f64, f64)| !(len <= 0.0 || br <= r);
    judged.shank_bands().into_iter().chain(judged.holder_bands()).filter(wide).map(|(above, br, _)| (above, br + e)).collect()
}

/// `warns` without the convictions of upright lateral rapids at or above
/// the clearance plane (or under it, when `under_plane` is set, #5766) that
/// travel only over stock the program ahead already cut under them (see
/// the module doc).
pub fn acquit_traverses_by_prior(
    path: &Toolpath,
    mode: Mode,
    prior: &Columns<'_>,
    cx: &Traverse<'_>,
    warns: &mut Vec<Warning>,
) {
    let numbers = [cx.tool_r, cx.clearance_z, cx.z_tol, cx.excess, prior.cell()];
    if matches!(mode, Mode::Radial | Mode::Revolve | Mode::Rotary)
        || !numbers.iter().all(|v| v.is_finite())
        || cx.tool_r < 0.0
        || prior.cell() <= 0.0
    {
        return;
    }
    let named: Vec<usize> = warns.iter().filter_map(|w| if let Warning::ShankHit { at, .. } = *w { Some(at) } else { None }).collect();
    warns.retain_mut(|w| {
        let Warning::RapidInStock { at } = *w else { return true };
        let Some(m) = path.moves.get(at) else { return true };
        if m.kind != MoveKind::Rapid || !m.axis.is_none_or(|a| is_upright(&a)) {
            return true;
        }
        if !(m.from.is_finite() && m.to.is_finite()) {
            return true;
        }
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let low = m.from.z.min(m.to.z);
        let lateral = dx * dx + dy * dy > cx.z_tol * cx.z_tol;
        if !lateral || (low < cx.clearance_z - cx.z_tol && !cx.under_plane) {
            return true;
        }
        let e = cx.excess.max(0.0);
        let over_part = top_within(&[cx.part], (a, b), cx.tool_r + e).is_some_and(|top| low - e < top - cx.z_tol);
        if over_part || !prior_clear(prior, (a, b), cx.tool_r, low, cx.z_tol) {
            return true;
        }
        // #8959: the tip is in air; the wider bands over it answer for themselves.
        let part = !bands_clear_part(cx, (a, b), low - e);
        if !part && prior_band_ceiling(prior, (a, b), cx.bands).is_some_and(|z| z <= low + cx.z_tol) {
            return false;
        }
        *w = Warning::ShankHit { at, part, point: None, short_mm: 0.0 };
        !named.contains(&at) // one word per move
    });
}

/// Whether every wide band rides over the part under its own capsule, the
/// tip at `tip`: each facet is read at its highest point over the strip
/// that the band sweeps, so a slope that only starts under the holder is
/// not read at its far end.
fn bands_clear_part(cx: &Traverse<'_>, (a, b): (Point2, Point2), tip: f64) -> bool {
    cx.bands.iter().all(|&(above, r)| {
        let near = cx.part.iter().filter(|t| top_within(&[std::slice::from_ref(*t)], (a, b), r).is_some());
        (tip + above).is_finite() && r.is_finite() && top_over(near, a, b, r).is_none_or(|top| tip + above >= top - cx.z_tol)
    })
}

/// The lowest tip height at which every wide band clears the prior columns
/// under the capsule that it sweeps along the plan segment `a`-`b`:
/// [`prior_capsule_top`] at the band's radius, less the band's height over
/// the tip. `NEG_INFINITY` with no band, or with none over a column. A
/// number that is not finite, or a capsule that cannot be read, is no
/// proof: `None`. The 3D Finish links ride on this bound too (#8959), so a
/// hop that they lower is one that verify acquits.
pub fn prior_band_ceiling(dex: &Columns<'_>, ab: (Point2, Point2), bands: &[WideBand]) -> Option<f64> {
    bands.iter().try_fold(f64::NEG_INFINITY, |low, &(above, r)| {
        let top = prior_capsule_top(dex, ab, r)?;
        above.is_finite().then(|| low.max(top - above))
    })
}

/// The lowest tip height at which every wide band clears the part under the
/// capsule that it sweeps along the plan segment `a`-`b`: each band reads the
/// part as [`bands_clear_part`] reads it, the facet's own top within the
/// capsule at the band's radius, then the highest part point over the strip,
/// less the band's height over the tip. A band that reads no part contributes
/// nothing; `NEG_INFINITY` with no band. A number that is not finite is no
/// proof: `None`. The 3D Finish links lift a lowered hop over this bound too
/// (#9080), so a hop they lower is one that verify acquits.
pub fn part_band_ceiling(part: &[Triangle], (a, b): (Point2, Point2), bands: &[WideBand]) -> Option<f64> {
    bands.iter().try_fold(f64::NEG_INFINITY, |low, &(above, r)| {
        let top = top_over(part.iter().filter(|t| top_within(&[std::slice::from_ref(*t)], (a, b), r).is_some()), a, b, r);
        (above.is_finite() && r.is_finite()).then(|| top.map_or(low, |z| low.max(z - above)))
    })
}

/// Whether every prior column under the capsule of radius `r` (padded by
/// one cell diagonal) about the plan segment `a`-`b` stands at or under
/// `low` (less `z_tol`): [`prior_capsule_top`] read against `low`.
fn prior_clear(dex: &Columns<'_>, ab: (Point2, Point2), r: f64, low: f64, z_tol: f64) -> bool {
    prior_capsule_top(dex, ab, r).is_some_and(|top| top <= low + z_tol)
}

/// The highest prior column under the capsule of radius `r` (padded by
/// one cell diagonal) about the plan segment `a`-`b`: every column whose
/// centre lies in it, not a sample of them. The pad is `cell * sqrt(2)`
/// because `cut_chord` marks a column cut when the disc covers its
/// centre, while a face edge midway between rows and a 90-degree outside
/// corner can stand that far from the nearest uncut centre (#5873). The
/// same pad still covers the #2121 case of a capsule that meets no
/// centre. On the sure grid (#6224) a column bounds its whole cell, so
/// the pad is a margin, not the proof. A capsule over no column is off
/// the grid, air: `NEG_INFINITY`. An unreadable column, too many of them
/// or a number that is not finite is no proof: `None`. The 3D Finish
/// links (#5837) lower a hop only on this bound, the one verify judges.
pub fn prior_capsule_top(dex: &Columns<'_>, (a, b): (Point2, Point2), r: f64) -> Option<f64> {
    let cell = dex.cell();
    if !(cell > 0.0 && r.is_finite() && r >= 0.0 && a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
        return None;
    }
    let o = dex.origin();
    let rr = r + cell * std::f64::consts::SQRT_2;
    // The capsule's box in lattice indices, clamped to the grid: a NaN
    // bound fails the count check below.
    let lo = |v: f64, o: f64| ((v - rr - o) / cell).floor().max(0.0);
    let hi = |v: f64, o: f64, n: usize| ((v + rr - o) / cell).ceil().min(n as f64);
    let (ix0, ix1) = (lo(a.x.min(b.x), o.x), hi(a.x.max(b.x), o.x, dex.nx()));
    let (iy0, iy1) = (lo(a.y.min(b.y), o.y), hi(a.y.max(b.y), o.y, dex.ny()));
    let (nx, ny) = ((ix1 - ix0).max(0.0), (iy1 - iy0).max(0.0));
    let count = nx * ny;
    if !count.is_finite() || count > MAX_CELLS {
        return None;
    }
    let r2 = rr * rr;
    let (ix0, iy0) = (ix0 as usize, iy0 as usize);
    let mut top = f64::NEG_INFINITY;
    for iy in iy0..iy0.saturating_add(ny as usize) {
        for ix in ix0..ix0.saturating_add(nx as usize) {
            if dist2_seg(dex.center(ix, iy), a, b) > r2 {
                continue;
            }
            // A height that is not a number is unknown: the raw stock.
            let z = dex.top_at(ix, iy);
            if z.is_nan() {
                return None;
            }
            top = top.max(z);
        }
    }
    Some(top)
}

#[cfg(test)]
#[path = "prior_traverse_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "prior_traverse_bands_tests.rs"]
mod bands_tests;
