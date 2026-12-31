//! #9019 / #9161: a rings bore whose rapid down ends in uncut stock over a
//! mouth is planned again, with that hole's entry above the stock (the #1559
//! carry, for each hole). Cuts already made by earlier levels of the same hole
//! or by earlier holes of the same operation lower the surface seen by later
//! rapids, matching verify's rapid law; our own design notes, no vendor
//! material consulted.

use std::ops::Range;

use super::super::super::{GenError, Z_TOL};
use super::super::super::drill_prior::PriorCell;
use super::super::{CARRIED_STOCK_NOTE, disc, raw_top};
use super::LevelStock;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::machining2d::{BoreHole, BoreParams, BoreStrategy, PassStart, bore_carried, bore_started_ranges};
use crate::stock_sim::Columns;

/// One cutting chord of the plain bore plan: XY endpoints, cleared Z, and the
/// move index that cut it.
type Cut = (Point2, Point2, f64, usize);

/// Sample density of the tool footprint disc, matching `verify::rapids_in_stock`.
const RIM: usize = 16;
const RINGS: usize = 8;

impl LevelStock<'_> {
    /// The bore of `p`, and the highest stock over the operation's Top
    /// that a first entry was raised over. The plain plan stays, move
    /// for move, unless one of its rapids down ends in uncut stock. Only the
    /// holes with such a rapid are raised, so a hole that an operation
    /// ahead, an earlier hole of this operation, or an earlier level of this
    /// hole cleared keeps its short feed. A helical bore starts over the
    /// top of the whole stock already. Where the raised plan is refused,
    /// the plain plan stays with a note, and the rapid law blocks it.
    pub fn bore(&self, p: &BoreParams, start: PassStart, prior: &mut PriorCell) -> Result<(Toolpath, Option<f64>), GenError> {
        let (mut plain, ranges) = bore_started_ranges(p, start)?;
        if p.strategy != BoreStrategy::Rings || !(self.upright && self.boxed) {
            return Ok((plain, None));
        }
        let chord_tol = p.tolerance.clamp(1e-4, 0.01);
        let cuts = extract_cuts(&plain, chord_tol);
        let over: Vec<Option<f64>> = p
            .holes
            .iter()
            .zip(ranges.iter())
            .map(|(h, range)| self.over_mouth(p, h, &plain, range.clone(), &cuts, chord_tol, prior))
            .collect();
        let Some(top) = over.iter().flatten().copied().reduce(f64::max) else {
            return Ok((plain, None));
        };
        match bore_carried(p, start, &over) {
            // The shared carried-stock note names the operation's Top.
            Ok(raised) if self.top.is_some_and(|t| t < top - Z_TOL) => Ok((raised, Some(top))),
            // A mouth under that Top: the note is about the hole.
            Ok(mut raised) => {
                raised.notes.push(format!(
                    "{CARRIED_STOCK_NOTE} stock stands to Z{top:.3} over the mouth of a hole - \
                     the first rapid stops above it and the tool feeds down through it"
                ));
                Ok((raised, None))
            }
            Err(GenError::Cancelled) => Err(GenError::Cancelled),
            Err(why) => {
                plain.notes.push(format!(
                    "{CARRIED_STOCK_NOTE} stock stands to Z{top:.3} over a hole, and the bore cannot start above it ({why}) - \
                     its first rapid stays under that stock; face the stock first"
                ));
                Ok((plain, None))
            }
        }
    }

    /// The stock over hole `h`, where a rapid down of `path` in `range`
    /// ends in uncut stock. The read covers the whole disc that the tool
    /// sweeps, and credits cuts already made in `path` before each rapid.
    #[allow(clippy::too_many_arguments)]
    fn over_mouth(
        &self,
        p: &BoreParams,
        h: &BoreHole,
        path: &Toolpath,
        range: Range<usize>,
        cuts: &[Cut],
        chord_tol: f64,
        prior: &mut PriorCell,
    ) -> Option<f64> {
        let sweep = (h.radius - p.stock_to_leave).max(self.tool_r);
        let near = beside(self.stock(), h, sweep + self.tool_r);
        let region = disc(h.xy, sweep)?;
        let raw_m = match raw_top(&region, &near) {
            Ok(Some(z)) if z.is_finite() && z > h.top_z + Z_TOL => z,
            _ => return None,
        };
        // #9161: the post gate acquits vertical rapids only on the sure prior
        // grid (`prior_reread::acquit_dives`, #6260; a carried stock has none,
        // #7236). Read the program ahead on the same sure grid so the plain
        // plan is never kept where the post gate will still convict a rapid.
        let sure_grid = self.analytic.then(|| prior.sure()).flatten();
        let m = sure_grid
            .and_then(|d| crate::stock_sim::region_top(&region, &Columns::of_grid(d)))
            .map_or(raw_m, |z| raw_m.min(z));
        if !m.is_finite() || m <= h.top_z + Z_TOL {
            return None;
        }
        let foot_r = (self.tool_r - chord_tol).max(0.0);
        for i in range {
            let Some(mv) = path.moves.get(i) else {
                continue;
            };
            if mv.kind != MoveKind::Rapid {
                continue;
            }
            let vertical = (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y) <= Z_TOL;
            if !(vertical && mv.to.z < mv.from.z && mv.to.z < m - Z_TOL) {
                continue;
            }
            let q = Point2::new(mv.to.x, mv.to.y);
            // The raw stock under the disc; a disc the stock does not reach
            // stands in air, one that cannot be read is the region's top.
            let raw = match disc(q, self.tool_r).map(|d| raw_top(&d, &near)) {
                Some(Ok(Some(z))) => z.min(m),
                Some(Ok(None)) => continue,
                _ => m,
            };
            let before_op = sure_grid
                .and_then(|d| crate::verify::prior_surface(&Columns::of_grid(d), q, self.tool_r))
                .map_or(raw, |pz| pz.min(raw));
            if mv.to.z >= before_op - Z_TOL {
                continue;
            }
            // #9161: earlier levels of this hole or earlier holes of this
            // operation may already have cleared the tool's footprint at `q`.
            let own = own_surface_before(cuts, i, q, foot_r, self.tool_r);
            if mv.to.z < before_op.min(own) - Z_TOL {
                return Some(m);
            }
        }
        None
    }
}

/// Cutting chords of `path`, preserving move indices for cut-order queries.
fn extract_cuts(path: &Toolpath, chord_tol: f64) -> Vec<Cut> {
    let mut cuts = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        push_move_cuts(m, chord_tol, i, &mut cuts);
    }
    cuts
}

/// The cuts one cutting move `m` proves, matching `verify::rest::move_cuts`:
/// a flat move clears its swept disc to its Z; a sloped move clears its XY
/// span to its shallower Z and its deeper endpoint disc to its deeper Z.
fn push_move_cuts(m: &Move, chord_tol: f64, i: usize, out: &mut Vec<Cut>) {
    let (z0, z1) = (m.from.z, m.to.z);
    if !(z0.is_finite() && z1.is_finite()) {
        return;
    }
    let sloped = z0 != z1;
    let span = if sloped { z0.max(z1) } else { z1 };
    for (a, b) in m.chords(chord_tol) {
        out.push((a, b, span, i));
    }
    if sloped {
        let deep = if z1 < z0 { m.to } else { m.from };
        let p = Point2::new(deep.x, deep.y);
        out.push((p, p, deep.z, i));
    }
}

/// The highest surface left by cuts strictly before move `upto` over the
/// tool's footprint at `c`. Returns `f64::INFINITY` if any sample in the
/// footprint was not swept by an earlier cut.
fn own_surface_before(cuts: &[Cut], upto: usize, c: Point2, foot_r: f64, tool_r: f64) -> f64 {
    let reach = tool_r + 1e-9;
    let reach2 = reach * reach;
    let pad = foot_r + reach;
    let near: Vec<(Point2, Point2, f64)> = cuts
        .iter()
        .take_while(|&&(_, _, _, idx)| idx < upto)
        .filter(|&&(a, b, _, _)| {
            let (min_x, max_x) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
            let (min_y, max_y) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
            !(max_x < c.x - pad || min_x > c.x + pad || max_y < c.y - pad || min_y > c.y + pad)
        })
        .map(|&(a, b, z, _)| (a, b, z))
        .collect();
    if near.is_empty() {
        return f64::INFINITY;
    }
    let mut highest = f64::NEG_INFINITY;
    for s in footprint(c, foot_r) {
        let mut best = f64::INFINITY;
        for &(a, b, z) in &near {
            if z < best
                && !(a.x.max(b.x) < s.x - reach || a.x.min(b.x) > s.x + reach)
                && !(a.y.max(b.y) < s.y - reach || a.y.min(b.y) > s.y + reach)
                && dist2_seg(s, a, b) <= reach2
            {
                best = z;
            }
        }
        if !best.is_finite() {
            return f64::INFINITY;
        }
        highest = highest.max(best);
    }
    highest
}

/// Sample points of the tool footprint disc about `c` (`verify::rapids::footprint`).
fn footprint(c: Point2, d: f64) -> impl Iterator<Item = Point2> {
    let d = if d.is_finite() && d > 0.0 { d } else { 0.0 };
    let rings = if d > 0.0 { RINGS } else { 0 };
    std::iter::once(c).chain((1..=rings).flat_map(move |k| {
        let rad = d * k as f64 / RINGS as f64;
        let n = (RIM * k).div_ceil(RINGS).max(1);
        (0..n).map(move |j| {
            let t = std::f64::consts::TAU * j as f64 / n as f64;
            Point2::new(c.x + rad * t.cos(), c.y + rad * t.sin())
        })
    }))
}

/// Squared distance from point `p` to segment `a..b`.
fn dist2_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (qx, qy) = (a.x + t * dx, a.y + t * dy);
    let (ex, ey) = (p.x - qx, p.y - qy);
    ex * ex + ey * ey
}

/// The facets whose XY box comes within `r` of the hole's axis: the only
/// ones that a disc in the hole can read, so a large mesh is clipped once.
fn beside(stock: &[Triangle], h: &BoreHole, r: f64) -> Vec<Triangle> {
    let reach = |c: f64, v: [f64; 3]| {
        let (lo, hi) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
        // A facet that no number can place is kept: the reader refuses it.
        !(lo > c + r || hi < c - r)
    };
    stock
        .iter()
        .filter(|t| reach(h.xy.x, [t.a.x, t.b.x, t.c.x]) && reach(h.xy.y, [t.a.y, t.b.y, t.c.y]))
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    #[test]
    fn sloped_move_credits_shallower_z_on_span_and_deeper_z_at_deep_end() {
        // Sloped cut from (0, 0, 20) down to (10, 0, 10) with tool_r = 4.
        let mv = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 20.0), Point3::new(10.0, 0.0, 10.0), Some(300.0));
        let path = Toolpath::new(vec![mv]);
        let cuts = extract_cuts(&path, 0.01);
        let (foot_r, tool_r) = (3.99, 4.0);
        // Midpoint (5, 0) lies on the sloped span, not inside the deep-end disc:
        // must credit the shallower Z (20.0), never the deeper Z (10.0).
        let mid = own_surface_before(&cuts, 1, Point2::new(5.0, 0.0), foot_r, tool_r);
        assert!((mid - 20.0).abs() < 1e-9, "sloped span must credit shallower Z20, got {mid}");
        // Deep endpoint (10, 0) has its full tool footprint cleared by the deep-end disc:
        // must credit the deeper Z (10.0).
        let deep = own_surface_before(&cuts, 1, Point2::new(10.0, 0.0), foot_r, tool_r);
        assert!((deep - 10.0).abs() < 1e-9, "deep-end disc must credit deeper Z10, got {deep}");
    }

    #[test]
    fn own_surface_before_checks_full_footprint_not_centre_alone() {
        // Cut at (3.5, 0) with tool_r = 4 clears centre (0, 0) to Z10,
        // but leaves the far rim at (-3.99, 0) uncleared (dist 7.49 > 4).
        let mv = Move::new(MoveKind::Feed, Point3::new(3.5, 0.0, 10.0), Point3::new(3.5, 0.0, 10.0), Some(300.0));
        let path = Toolpath::new(vec![mv]);
        let cuts = extract_cuts(&path, 0.01);
        let z = own_surface_before(&cuts, 1, Point2::new(0.0, 0.0), 3.99, 4.0);
        assert!(z.is_infinite(), "partial footprint overlap must not clear rapid, got {z}");
    }
}
