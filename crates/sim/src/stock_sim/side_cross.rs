//! Cut slope bounds, and the thin metal of `side_feature` in the reads of a body: the
//! places of `side_reach`, and the columns after a tilted turn (#9670).
//!
//! Provenance: exact cone/turn bounds over the simulation's own `History` cuts.

use std::sync::Arc;

use super::carry::Body;
use super::carry_cover::REACH;
use super::carry_cut::Cut;
use super::carry_exact::Frame;
use super::carry_history::History;
use super::dexel::Dexel;
use super::side_feature::{Feature, PAIRS, features};
use crate::geometry::Point3;

/// Steepness classification for a cut overlapping a side interval (#9670).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum SteepKind {
    Fixed(f64),
    Round { cr: f64, floor: f64 },
}

/// Outward slope bound for `cut` along the side (#9670). Returns `None` when
/// standard branch-and-bound (`4.0`) always holds for `cut`.
pub(super) fn cut_steep(cut: &Cut, along_x: bool, sign: f64) -> Option<SteepKind> {
    let q = cut.frame.q;
    let axis = [q[0][2], q[1][2], q[2][2]];
    let (a_out, a_at, a_ray) = if along_x { (axis[0], axis[1], axis[2]) } else { (axis[1], axis[0], axis[2]) };
    let level_in_plane = cut.profile.motion.from.z == cut.profile.motion.to.z && a_at.abs() < 1e-6 && a_ray.abs() < 1e-6 && a_out.abs() > 1e-6;
    if cut.profile.flat_endmill() {
        if q[2][2] == 0.0 && cut.profile.motion.from.z == cut.profile.motion.to.z && (a_at.abs() < 1e-6 || a_out.abs() < 1e-6) {
            return None;
        }
        if a_out.abs() > 1e-6 {
            let slope = (a_at.hypot(a_ray) / a_out.abs()).clamp(4.0, 64.0);
            return (slope > 4.0).then_some(SteepKind::Fixed(slope));
        }
        return Some(SteepKind::Fixed(32.0));
    }
    if let Some(cot) = cut.profile.cone {
        if level_in_plane && cut.profile.motion.arc.is_none_or(|a| a.plane.is_xy()) {
            return (cot > 4.0).then_some(SteepKind::Fixed(cot));
        }
        return Some(SteepKind::Fixed(cot.clamp(16.0, 64.0)));
    }
    if let Some(cr) = cut.profile.round_corner()
        && level_in_plane
        && a_out.abs() > 1.0 - 1e-6
        && cut.profile.motion.arc.is_none_or(|a| a.plane.is_xy())
    {
        let z_min = cut.profile.motion.from.z.min(cut.profile.motion.to.z);
        let tip = cut.frame.apply(Point3::new(0.0, 0.0, z_min));
        let floor = sign * if along_x { tip.x } else { tip.y };
        return Some(SteepKind::Round { cr, floor });
    }
    // A ball or a bull-nose on a sloped move (#9887): two faces that lean by `a` meet in an
    // edge of cot(a) to 1, as those of a flat tool do. An arc can be steeper than its chord.
    let m = &cut.profile.motion;
    let (run, fall) = ((m.to.x - m.from.x).hypot(m.to.y - m.from.y), (m.to.z - m.from.z).abs());
    if fall > 0.0 {
        let slope = if m.arc.is_some() { 64.0 } else { (run / fall).clamp(4.0, 64.0) };
        return Some(SteepKind::Fixed(slope));
    }
    None
}

impl History {
    /// The thin metal between the walls of the cuts, for a grid of `gap`: found one time
    /// for a history that does not change.
    pub(super) fn thin(&self, gap: f64) -> Arc<Vec<Feature>> {
        self.reach_cache.thin(self, gap, || features(self, gap, PAIRS))
    }
}

/// More places on a side where thin metal stands, and the strips where it is not known
/// (#9670). Between two places there is one more: a tooth can be widest there.
pub(super) fn side_crossings(thin: &[Feature], along_x: bool, low: f64, sign: f64, (from, to): (f64, f64), cell: f64) -> (Vec<f64>, Vec<(f64, f64)>) {
    let (mut places, mut blind) = (Vec::new(), Vec::new());
    let at = |p: Point3| if along_x { (p.y, p.x * sign) } else { (p.x, p.y * sign) };
    for f in thin {
        for (a, b) in f.ends().map(|e| (at(e.0), at(e.1))).filter(|(a, b)| a.1.max(b.1) >= low) {
            if f.unread {
                blind.push((a.0.min(b.0) - cell, a.0.max(b.0) + cell));
            } else {
                // Inside the line: where two floors meet, a read on their level finds both.
                let inside = (b.0 - a.0).clamp(-0.001, 0.001);
                places.extend([a.0 + inside, b.0 - inside]);
            }
        }
    }
    places.retain(|v| *v > from && *v < to);
    places.sort_by(f64::total_cmp);
    places.dedup_by(|b, a| *b - *a < 1e-4);
    let between: Vec<f64> = places.windows(2).filter(|w| w[1] - w[0] < cell).map(|w| 0.5 * (w[0] + w[1])).collect();
    places.extend(between);
    (places, blind)
}

/// Put the thin metal of a tilted stock that the columns of `body` miss into them (#9670).
/// The covering read that comes next spreads each column over its block and `margin` more,
/// so metal that it reaches from there stays as it is read.
pub(super) fn fold_tilted_features(body: &mut Body, thin: &[Feature], turn: Frame, margin: f64) {
    let (x0, y0, c, nx, ny) = (body.dex.x0, body.dex.y0, body.dex.cell, body.dex.nx, body.dex.ny);
    if thin.is_empty() || nx == 0 || ny == 0 || !(c.is_finite() && c > 0.0) {
        return;
    }
    let none = (f64::INFINITY, f64::NEG_INFINITY);
    let read: Vec<(f64, f64)> = (0..nx * ny).map(|k| if body.empty_at(k) { none } else { (body.floor_at(k), body.dex.top_at(k)) }).collect();
    let mut found = read.clone();
    let column = |p: Point3| {
        let at = |v: f64, from: f64, n: usize| (((v - from) / c).floor().max(0.0) as usize).min(n - 1);
        (at(p.x, x0, nx), at(p.y, y0, ny))
    };
    let held = |(ix, iy): (usize, usize)| {
        let block = |i: usize, n: usize| i.saturating_sub(REACH)..(i + REACH + 1).min(n);
        let cells = block(iy, ny).flat_map(|v| block(ix, nx).map(move |u| u + v * nx));
        cells.map(|k| read[k]).fold(none, |a, b| (a.0.min(b.0), a.1.max(b.1)))
    };
    let mut changed = false;
    for (a, b) in thin.iter().flat_map(Feature::ends) {
        let (a, b) = (turn.apply(a), turn.apply(b));
        let parts = ((b.x - a.x).hypot(b.y - a.y) / (0.5 * c)).ceil().clamp(1.0, 1e5) as u32;
        let at = |i: u32| {
            let t = f64::from(i) / f64::from(parts);
            Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
        };
        for (p, q) in (0..parts).map(|i| (at(i), at(i + 1))) {
            let (lo, hi) = (p.z.min(q.z), p.z.max(q.z));
            for cell in [column(p), column(q)] {
                let near = held(cell);
                if lo >= near.0 - margin && hi <= near.1 + margin {
                    continue;
                }
                let own = &mut found[cell.0 + cell.1 * nx];
                *own = (own.0.min(lo), own.1.max(hi));
                changed = true;
            }
        }
    }
    if !changed {
        return;
    }
    let (floor, top): (Vec<f64>, Vec<f64>) = found.into_iter().unzip();
    let stock_z = top.iter().copied().filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
    match Body::from_parts(Dexel::from_grid(x0, y0, c, nx, ny, stock_z, top), floor, body.floor_judged()) {
        Ok(seen) => *body = seen,
        Err(e) => tracing::warn!("#9670: the thin metal of a tilted stock is not in its columns: {e}"),
    }
}
