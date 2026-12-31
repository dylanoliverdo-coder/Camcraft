//! Law (d6), the shank and the holder on a lateral rapid (#9001) - our own reading of the shop rule "the whole tool, not the tip, must clear the work on a rapid" (machine-tool handbooks) on the verifier's rest model; no vendor material consulted.
//!
//! Law (d) reads a lateral rapid under the cutter's disc, and only inside
//! the stock outline. A drill that hops beside the block has its cutter in
//! air, and a holder or a wide shank over the edge goes through the block.
//! This law reads each shank and holder band wider than the cutter
//! ([`super::wide_bands`]), at its own radius and its own height, over the
//! whole capsule that it sweeps. The rapid is read level at its low end.
//!
//! Two readings, and a rapid is named only when both of them find stock:
//!
//! 1. [`rapid_stack_suspects`]: the solid of the raw stock. A band that
//!    rides over each facet of a closed shell under its capsule is clear,
//!    and so is one that no facet comes near. This reading has no grid, so a
//!    holder that passes beside the block by less than a cell is clear.
//! 2. [`rapid_stack_hits`]: the stock that stands, cell by cell. A cell under
//!    the capsule holds the lower of what the program ahead left and what
//!    the cuts of this path before the rapid left. The program ahead is read
//!    on a grid whose columns bound their whole cells from above
//!    ([`crate::stock_sim::simulate_sure`]). With no such grid the raw stock
//!    stands: its outline and the shadow of its facets
//!    ([`super::rapid_shadow`]), up to its top under the capsule. The cuts of this
//!    path are read at two points of the cell, the one nearest to the trace
//!    and the centre, so a sliver of its own that is thinner than a cell can
//!    pass between them.
//!
//! Where the raw stock is known by the box round it only (a stock carried from
//! an earlier setup), [`rapid_stack_unproved`] reads the first way again, on
//! the solids that the stock is inside of. It only takes a rapid from the list.
//!
//! The finding is [`Warning::ShankHit`], the word of law (c) for a feed at
//! that place. A rapid that another law named keeps that word alone. A
//! number that is not finite, and a capsule over more than [`MAX_CELLS`]
//! cells, prove nothing: the rapid is named. Not read here: a leaning rapid
//! ([`super::rapids_posed`]), a rapid with no travel in XY, and the modes
//! whose bands other laws own (undercut, radial, rotary, turning). A turning
//! path that rides on the centre of its nose is one of those: its mode is
//! `Envelope` or `Revolve`. A boring bar keeps its nose radius on a mill too,
//! where its path is the tip's, and it is read as each other tool (#9059).

use super::laws::dist2_seg;
use super::prior_traverse::{wide_bands, WideBand};
use super::rapid_shadow::Shadow;
use super::rest::Rest;
use super::stock_top::top_within;
use super::stock_top_shell::closed_shell;
use super::traverse_solids::top_over;
use super::types::{Mode, VerifyContext, Warning};
use super::upright::is_upright;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;
use crate::stock_sim::Columns;

/// The most cells one band is read over; past it the rapid is named. The
/// count is that of the box round the capsule, so a long diagonal hop of a
/// small cutter with nothing ahead can be named for its size alone.
const MAX_CELLS: f64 = 4_000_000.0;

/// The stock that a rapid can meet, in the path's own frame.
#[derive(Clone, Copy)]
pub struct StandingStock<'a> {
    /// The solid of the raw stock, `None` when its mesh proves nothing (an
    /// unknown chord) or there is no stock.
    pub solid: Option<&'a [Triangle]>,
    /// The outline of the raw stock; `None` reads the context's own.
    pub outline: Option<&'a Region>,
    /// The facets of the raw stock, with a `solid` or without one. Their shadow
    /// is stock too: an outline from slices can end inside the metal (#9350).
    pub facets: Option<&'a [Triangle]>,
    /// What the program ahead surely cut; `None` is the raw stock.
    pub prior: Option<&'a Columns<'a>>,
}

/// What a reading takes of a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reads {
    /// The shank and the holder on a lateral rapid; other laws read the rest.
    Stack,
    /// The cutter too, and a rapid straight down: for a place of the path that
    /// no other law reads (#9281, a copy of a pattern folder).
    Whole,
}

/// The trace of `m` and the height of its low end, when this law reads it. A
/// rapid straight up starts where the move before it ended: nothing is new.
fn trace(m: &Move, z_tol: f64, reads: Reads) -> Option<(Point2, Point2, f64)> {
    if m.kind != MoveKind::Rapid || !m.axis.is_none_or(|a| is_upright(&a)) || !(m.from.is_finite() && m.to.is_finite()) {
        return None;
    }
    let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let read = dx * dx + dy * dy > z_tol * z_tol || reads == Reads::Whole && m.to.z < m.from.z;
    read.then(|| (a, b, m.from.z.min(m.to.z)))
}

/// The bands this law reads: `(bottom over the tip, radius)`, the radius
/// grown by the model excess and less the gouge tolerance, as law (d)
/// reads the cutter's disc. The cutter is the first one of [`Reads::Whole`].
/// None in a mode whose bands other laws own; at a copy an undercut has them,
/// and a path on the centre of its nose has its cutter alone.
fn bands(cx: &VerifyContext, reads: Reads) -> Vec<WideBand> {
    // The mode says that the path is a turned one, not the nose alone (#9059).
    let nose = cx.mode == Mode::Envelope && cx.tool.nose_radius.is_finite() && cx.tool.nose_radius > 0.0;
    if matches!(cx.mode, Mode::Radial | Mode::Rotary | Mode::Revolve) || reads == Reads::Stack && (nose || cx.mode == Mode::Undercut) {
        return Vec::new();
    }
    // The tolerance never takes all of a thin cutter.
    let cutter = (reads == Reads::Whole).then(|| {
        let r = cx.tool.radius + cx.model_excess.max(0.0);
        (0.0, (r - cx.gouge_tol).max(0.5 * r))
    });
    let wide = if nose { Vec::new() } else { wide_bands(cx.tool, cx.cutter, cx.model_excess) };
    cutter.into_iter().chain(wide.into_iter().map(|(above, r)| (above, r - cx.gouge_tol))).collect()
}

/// [`rapid_suspects`] of the shank and the holder on a lateral rapid.
#[must_use]
pub fn rapid_stack_suspects(path: &Toolpath, cx: &VerifyContext, solid: Option<&[Triangle]>) -> Vec<usize> {
    rapid_suspects(path, cx, solid, Reads::Stack)
}

/// The rapids of `path` with a band that the solid of the raw stock does
/// not clear (the module doc's first reading). Cheap: it reads no grid and
/// no cut, so the caller cuts the program ahead only when a rapid is left.
#[must_use]
pub fn rapid_suspects(path: &Toolpath, cx: &VerifyContext, solid: Option<&[Triangle]>, reads: Reads) -> Vec<usize> {
    let bands = bands(cx, reads);
    let mut shell: Option<bool> = None;
    let mut out = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        let Some(at) = trace(m, cx.z_tol, reads) else { continue };
        let clear = bands.iter().all(|&band| {
            over_the_top(cx, at, band)
                || solid.filter(|s| *shell.get_or_insert_with(|| closed_shell(s))).is_some_and(|s| clears(cx, at, band, s))
        });
        if !clear {
            out.push(i);
        }
    }
    out
}

/// [`rapid_unproved`] of the shank and the holder on a lateral rapid.
#[must_use]
pub fn rapid_stack_unproved(path: &Toolpath, cx: &VerifyContext, solids: &[Vec<Triangle>], error: f64, suspects: &[usize]) -> Vec<usize> {
    rapid_unproved(path, cx, solids, error, suspects, Reads::Stack)
}

/// The rapids of `suspects` that `solids` do not clear. The stock is inside of
/// `solids` together, each grown by `error`, the largest distance that the true
/// stock stands past its mesh: a band that clears each of them clears the
/// stock. A solid that is no closed shell, no solid at all, and an error that
/// is no number prove nothing: each suspect stays.
#[must_use]
pub fn rapid_unproved(path: &Toolpath, cx: &VerifyContext, solids: &[Vec<Triangle>], error: f64, suspects: &[usize], reads: Reads) -> Vec<usize> {
    if suspects.is_empty() || solids.is_empty() || !(error.is_finite() && error >= 0.0) || !solids.iter().all(|s| closed_shell(s)) {
        return suspects.to_vec();
    }
    let cx = &VerifyContext { model_excess: cx.model_excess.max(0.0) + error, ..cx.clone() };
    let bands = bands(cx, reads);
    let clear = |i: usize| {
        path.moves.get(i).and_then(|m| trace(m, cx.z_tol, reads)).is_some_and(|at| {
            bands.iter().all(|&band| over_the_top(cx, at, band) || solids.iter().all(|s| clears(cx, at, band, s)))
        })
    };
    suspects.iter().copied().filter(|&i| !clear(i)).collect()
}

/// Whether each of `solids` is a closed shell, so that it bounds its stock.
#[must_use]
pub fn closed_solids(solids: &[Vec<Triangle>]) -> bool {
    solids.iter().all(|s| closed_shell(s))
}

/// No column stands over the stock top.
pub(super) fn over_the_top(cx: &VerifyContext, (_, _, low): (Point2, Point2, f64), (above, _): WideBand) -> bool {
    low - cx.model_excess.max(0.0) + above >= cx.stock_top_z - cx.z_tol
}

/// Whether a band rides over each facet of the closed shell `solid` under its
/// capsule, or no facet comes near it.
pub(super) fn clears(cx: &VerifyContext, (a, b, low): (Point2, Point2, f64), (above, r): WideBand, solid: &[Triangle]) -> bool {
    let h = low - cx.model_excess.max(0.0) + above;
    h.is_finite() && r.is_finite() && top_near(solid, a, b, r).is_none_or(|top| h >= top - cx.z_tol)
}

/// The highest that the facets within `r` of the trace stand over the strip
/// of half-width `r` about it; `None` when no facet comes that near.
fn top_near(solid: &[Triangle], a: Point2, b: Point2, r: f64) -> Option<f64> {
    let r = r.max(0.0);
    let near = solid.iter().filter(|t| top_within(&[std::slice::from_ref(*t)], (a, b), r).is_some());
    top_over(near, a, b, r)
}

/// [`rapid_hits`] of the shank and the holder on a lateral rapid.
pub fn rapid_stack_hits(path: &Toolpath, cx: &VerifyContext, bodies: &[std::ops::Range<usize>], suspects: &[usize], stock: &StandingStock<'_>, warns: &mut Vec<Warning>) {
    rapid_hits(path, cx, bodies, (suspects, Reads::Stack), stock, warns);
}

/// Name each of the `suspects` ([`rapid_suspects`]) whose cutter, shank or
/// holder meets stock that stands at the rapid (the module doc's second
/// reading). `warns` are the findings so far: a rapid that they name as a
/// rapid in stock or a shank hit is not named again. `bodies` as
/// [`super::verify_bodies`] reads them.
pub fn rapid_hits(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    (suspects, reads): (&[usize], Reads),
    stock: &StandingStock<'_>,
    warns: &mut Vec<Warning>,
) {
    let named: std::collections::HashSet<usize> = warns
        .iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, .. } | Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect();
    let open: Vec<usize> = suspects.iter().copied().filter(|i| !named.contains(i)).collect();
    if open.is_empty() {
        return;
    }
    let bands = bands(cx, reads);
    let rest = Rest::new(path, cx, cx.gouge_tol, bodies);
    // An open shell bounds nothing: the raw stock then stands to its cap.
    let stock = &StandingStock { solid: stock.solid.filter(|s| stock.prior.is_none() && closed_shell(s)), ..*stock };
    for i in open {
        let Some((a, b, low)) = path.moves.get(i).and_then(|m| trace(m, cx.z_tol, reads)) else { continue };
        let tip = low - cx.model_excess.max(0.0);
        if let Some(n) = bands.iter().enumerate().position(|(n, &(above, r))| {
            let conical = reads == Reads::Whole && n == 0;
            meets(&rest, stock, i, (a, b), (tip + above, r), conical)
        }) {
            let cutter = reads == Reads::Whole && n == 0;
            warns.push(if cutter { Warning::RapidInStock { at: i } } else { Warning::ShankHit { at: i, part: false, point: None, short_mm: 0.0 } });
        }
    }
}

/// The cells a band is read on: origin, side and count.
struct Lattice {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: f64,
    ny: f64,
}

/// Minimum plan distance from segment `a`-`b` to cell `[c.x - half, c.x + half] x [c.y - half, c.y + half]`.
fn min_dist_cell_to_seg(c: Point2, half: f64, a: Point2, b: Point2) -> f64 {
    let (x0, x1, y0, y1) = (c.x - half, c.x + half, c.y - half, c.y + half);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let mut hits = true;
    for (p, q) in [(-dx, a.x - x0), (dx, x1 - a.x), (-dy, a.y - y0), (dy, y1 - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                hits = false;
                break;
            }
        } else {
            let t = q / p;
            if p < 0.0 { t0 = t0.max(t); } else { t1 = t1.min(t); }
            if t0 > t1 {
                hits = false;
                break;
            }
        }
    }
    if hits {
        return 0.0;
    }
    let into = |q: Point2| Point2::new(q.x.clamp(x0, x1), q.y.clamp(y0, y1));
    let dist2 = |p: Point2, q: Point2| (p.x - q.x).powi(2) + (p.y - q.y).powi(2);
    let mut d2 = dist2(a, into(a)).min(dist2(b, into(b)));
    for corner in [Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)] {
        d2 = d2.min(dist2_seg(corner, a, b));
    }
    d2.sqrt()
}

/// Whether a band of radius `r` with its bottom at `h` meets stock that
/// stands before move `at`, along the trace `a`-`b`. When `conical` is true
/// and `cx.cutter` is present, each cell is checked at its lowest cutter
/// height (`h + cutter.lift_at(...)`) rather than the flat tip height `h`.
fn meets(rest: &Rest, stock: &StandingStock<'_>, at: usize, (a, b): (Point2, Point2), (h, r): (f64, f64), conical: bool) -> bool {
    let cx = rest.cx();
    if h >= cx.stock_top_z - cx.z_tol {
        return false;
    }
    let r = r.max(0.0);
    if !(h.is_finite() && r.is_finite()) {
        return true;
    }
    let lattice = match stock.prior {
        Some(p) => Lattice { x0: p.origin().x, y0: p.origin().y, cell: p.cell(), nx: p.nx() as f64, ny: p.ny() as f64 },
        // An eighth of the cutter's radius, the side that the grid of the
        // program ahead has, laid over the capsule's own box.
        None => {
            let cell = (cx.tool.radius / 8.0).clamp(0.05, 1.0);
            let (x0, y0) = (a.x.min(b.x) - r, a.y.min(b.y) - r);
            let n = |lo: f64, hi: f64| ((hi + r - lo) / cell).ceil().max(1.0);
            Lattice { x0, y0, cell, nx: n(x0, a.x.max(b.x)), ny: n(y0, a.y.max(b.y)) }
        }
    };
    let Lattice { x0, y0, cell, nx, ny } = lattice;
    if !(cell > 0.0 && cell.is_finite() && x0.is_finite() && y0.is_finite()) {
        return true;
    }
    let lo = |v: f64, o: f64| ((v - r - o) / cell).floor().max(0.0);
    let hi = |v: f64, o: f64, n: f64| ((v + r - o) / cell).ceil().min(n);
    let (ix0, ix1) = (lo(a.x.min(b.x), x0), hi(a.x.max(b.x), x0, nx));
    let (iy0, iy1) = (lo(a.y.min(b.y), y0), hi(a.y.max(b.y), y0, ny));
    let count = (ix1 - ix0).max(0.0) * (iy1 - iy0).max(0.0);
    if !count.is_finite() || count > MAX_CELLS {
        return true;
    }
    // The raw stock's top under this band, for a path with no grid ahead.
    let raw = match (stock.prior, stock.solid) {
        (None, Some(s)) => top_near(s, a, b, r).map_or(f64::NEG_INFINITY, |t| t.min(cx.stock_top_z)),
        _ => cx.stock_top_z,
    };
    let in_stock = |q: Point2| stock.outline.map_or_else(|| rest.in_stock(q), |o| o.contains(q));
    let half = cell * 0.5;
    let excess = cx.model_excess.max(0.0);
    let cutter = conical.then(|| super::Cutter::judged(cx.tool, cx.cutter));
    // A height that is no number is stock.
    let over_at = |z: f64, level: f64| z.partial_cmp(&(level + cx.z_tol)).is_none_or(|o| o.is_gt());
    // With no grid ahead the lattice is the capsule's own box, all of it read.
    let shadow = stock.facets.filter(|_| stock.prior.is_none() && over_at(raw, h)).map(|f| Shadow::of(f, (x0, y0), cell, (nx as usize, ny as usize)));
    (iy0 as usize..iy1 as usize).any(|iy| {
        (ix0 as usize..ix1 as usize).any(|ix| {
            let c = Point2::new(x0 + (ix as f64 + 0.5) * cell, y0 + (iy as f64 + 0.5) * cell);
            let Some(p) = reached(c, half, (a, b), r) else {
                return false; // the capsule does not reach the cell
            };
            let cell_h = match cutter {
                Some(cut) => h + cut.lift_at((min_dist_cell_to_seg(c, half, a, b) - excess).max(0.0)),
                None => h,
            };
            let standing = match stock.prior {
                Some(prior) => over_at(prior.top_at(ix, iy), cell_h),
                None => {
                    over_at(raw, cell_h)
                        && (shadow.as_ref().is_some_and(|s| s.covers(ix, iy))
                            || in_stock(p)
                            || in_stock(c)
                            || [(-half, -half), (half, -half), (half, half), (-half, half)]
                                .iter()
                                .any(|&(dx, dy)| in_stock(Point2::new(c.x + dx, c.y + dy))))
                }
            };
            standing
                && (over_at(rest.surface_before(p, at), cell_h)
                    || (dist2_seg(c, a, b) <= r * r && over_at(rest.surface_before(c, at), cell_h)))
        })
    })
}

/// A point of the cell (centre `c`, half side `half`) within `r` of the
/// segment `a`-`b`; `None` when the cell has none.
///
/// The trace's own point nearest to the centre, moved into the cell, answers
/// for almost each cell. On a sloped trace a corner can be nearer (#9049), so
/// a cell that this point drops is read at its corners and at the two ends of
/// the trace: the distance of a segment and a square that do not meet is
/// taken at a corner of the square or at an end of the segment. Where they
/// meet, one of these points is within a quarter of a cell of the trace.
fn reached(c: Point2, half: f64, (a, b): (Point2, Point2), r: f64) -> Option<Point2> {
    let into = |q: Point2| Point2::new(q.x.clamp(c.x - half, c.x + half), q.y.clamp(c.y - half, c.y + half));
    let dropped = |p: &Point2| dist2_seg(*p, a, b) > r * r;
    let near = into(nearest(c, a, b));
    if !dropped(&near) {
        return Some(near);
    }
    let corner = |x: f64, y: f64| Point2::new(c.x + x, c.y + y);
    [corner(-half, -half), corner(half, -half), corner(half, half), corner(-half, half), into(a), into(b)]
        .into_iter()
        .filter(|p| !dropped(p))
        .min_by(|p, q| dist2_seg(*p, a, b).total_cmp(&dist2_seg(*q, a, b)))
}

/// The point of the segment `a`-`b` nearest to `q`.
fn nearest(q: Point2, a: Point2, b: Point2) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + dx * t, a.y + dy * t)
}

#[cfg(test)]
#[path = "rapid_stack_tests.rs"]
mod tests;
