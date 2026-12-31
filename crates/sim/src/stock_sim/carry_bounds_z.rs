//! Cusp-aware Z bounds between grid column centers for [`Body::holding_bounds`] (#9670).
//!
//! [`Body::bounds_of`] reads top and floor Z only at lattice column centres.
//! Where cusps or ridges between two cuts stand further out in `+Z` or `-Z` than
//! any column centre (for example after a 180-degree flip), this module searches
//! candidate sub-cells with branch-and-bound on the cuts' exact swept envelopes.
//!
//! Provenance: 2D quadtree branch-and-bound (Land and Doig, 1960) over
//! exact `History` ray reads, bounded by convex pass envelopes (`side_cap::lift`).

use std::cell::Cell;

use super::carry::Body;
use super::carry_cut::Cut;
use super::carry_history::History;
use super::dexel_arc::ArcSweep;
use super::side_cap::lift;
use super::side_feature::Feature;
use crate::cl::MoveKind;
use crate::geometry::Point3;

const Z_CLOSE: f64 = 0.002;
const MIN_CELL: f64 = 0.002;
const Z_WORK: usize = 50_000;

#[cfg(test)]
thread_local! {
    /// How many limits of a cut were read ([`ZPass::bound_over`]).
    pub(super) static LIMITS: Cell<usize> = const { Cell::new(0) };
}

struct ZPass<'a> {
    cut: &'a Cut,
    from_top: bool,
    bbox: [f64; 4],
}

impl<'a> ZPass<'a> {
    fn from_cut(cut: &'a Cut) -> Option<Self> {
        let m = &cut.profile.motion;
        let q = cut.frame.q;
        if m.kind == MoveKind::Rapid || !m.is_finite() || q[2][2].abs() < 1.0 - 1e-6 {
            return None;
        }
        if m.from.z != m.to.z && m.arc.is_none() && (m.from.x != m.to.x || m.from.y != m.to.y) {
            return None;
        }
        if m.arc.is_some_and(|a| !a.plane.is_xy()) {
            return None;
        }
        let r = cut.reach();
        Some(Self { cut, from_top: q[2][2] > 0.0, bbox: r })
    }

    /// Exact safe `(top_cap, bottom_floor)` over `xy = [x0, x1, y0, y1]` in reader coordinates.
    fn bound_over(&self, xy: [f64; 4]) -> (Option<f64>, Option<f64>) {
        #[cfg(test)]
        LIMITS.with(|n| n.set(n.get() + 1));
        if xy[1] < self.bbox[0] || xy[0] > self.bbox[1] || xy[3] < self.bbox[2] || xy[2] > self.bbox[3] {
            return (None, None);
        }
        let prof = &self.cut.profile;
        let m = &prof.motion;
        let mut z_base = m.from.z.min(m.to.z);
        let mut far = 0.0_f64;
        if let Some(arc) = m.arc.filter(|a| a.plane.is_xy())
            && let Some(sw) = ArcSweep::of(m, arc)
        {
            let mid_local = self.cut.frame.back(Point3::new(0.5 * (xy[0] + xy[1]), 0.5 * (xy[2] + xy[3]), 0.0));
            let np = sw.nearest(mid_local.x, mid_local.y);
            // A helix is as low as its end only there.
            z_base = np.z;
            for (px, py) in [(xy[0], xy[2]), (xy[1], xy[2]), (xy[0], xy[3]), (xy[1], xy[3])] {
                let local = self.cut.frame.back(Point3::new(px, py, 0.0));
                far = far.max((local.x - np.x).hypot(local.y - np.y));
            }
        } else if m.arc.is_some() && m.from.z != m.to.z {
            return (None, None);
        } else {
            for (px, py) in [(xy[0], xy[2]), (xy[1], xy[2]), (xy[0], xy[3]), (xy[1], xy[3])] {
                let local = self.cut.frame.back(Point3::new(px, py, 0.0));
                let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 { (((local.x - m.from.x) * dx + (local.y - m.from.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                far = far.max((local.x - (m.from.x + dx * t)).hypot(local.y - (m.from.y + dy * t)));
            }
        }
        if far > prof.radius {
            return (None, None);
        }
        let h = z_base + lift(prof, far);
        let bound_z = self.cut.frame.apply(Point3::new(0.0, 0.0, h)).z;
        if !bound_z.is_finite() {
            return (None, None);
        }
        if self.from_top { (Some(bound_z), None) } else { (None, Some(bound_z)) }
    }
}

fn probe_z(history: &History, x: f64, y: f64, work: &Cell<usize>, lo_z: &mut f64, hi_z: &mut f64) {
    if work.get() >= Z_WORK {
        return;
    }
    if let Ok(spans) = history.coarse_spans(x, y, 0.0005, work) {
        let valid: Vec<(f64, f64)> = spans.into_iter().filter(|(a, b)| b - a > Body::FILM).collect();
        for (a, b) in valid {
            *lo_z = lo_z.min(a);
            *hi_z = hi_z.max(b);
        }
    }
}

/// Widen `lo_z` and `hi_z` over any cusp or narrow feature standing between
/// lattice column centres when `body` holds its exact `History` (#9670).
pub(super) fn widen_z(body: &Body, (b0, b1): (Point3, Point3), lo_z: &mut f64, hi_z: &mut f64) {
    let Some(history) = body.dex.history.as_ref().filter(|h| h.record) else {
        return;
    };
    if history.cuts.is_empty() || (*lo_z <= b0.z + Z_CLOSE && *hi_z >= b1.z - Z_CLOSE) {
        return;
    }
    let work = Cell::new(0);
    // Thin metal between two walls is known already.
    let thin = history.thin(body.dex.cell);
    if thin.iter().any(|f| f.unread) {
        tracing::warn!("#9670: the box of a carried stock can be short in Z: thin metal between its cuts was not searched to the end");
    }
    for (a, b) in thin.iter().filter(|f| !f.unread).flat_map(Feature::ends) {
        *lo_z = lo_z.min(a.z.min(b.z).max(b0.z));
        *hi_z = hi_z.max(a.z.max(b.z).min(b1.z));
    }
    let passes: Vec<Option<ZPass<'_>>> = history.cuts.iter().map(ZPass::from_cut).collect();
    // The cut that ended the last question mostly ends the next one too, so it is asked first
    // (#10188). It changes no answer: over a box that it does not reach, it has no limit.
    let ender = Cell::new(usize::MAX);
    let beats = |bx: [f64; 4], lo_z: f64, hi_z: f64| {
        let ask = |ids: &[usize]| {
            let near = ids.iter().filter_map(|&i| Some((i, passes.get(i)?.as_ref()?)));
            can_beat(near, bx, (lo_z, hi_z), (b0.z, b1.z), &ender)
        };
        ask(&[ender.get()]) && ask(&history.region_cut_ids(bx[0], bx[1], bx[2], bx[3]))
    };
    let d = &body.dex;
    let c = d.cell;
    let half = 0.5 * c;
    let need_lo = *lo_z > b0.z + Z_CLOSE;
    let need_hi = *hi_z < b1.z - Z_CLOSE;
    if !need_lo && !need_hi {
        return;
    }
    let mut stack = Vec::new();
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let ctr = d.center(ix, iy);
            let bx = [
                (ctr.x - half).max(b0.x),
                (ctr.x + half).min(b1.x),
                (ctr.y - half).max(b0.y),
                (ctr.y + half).min(b1.y),
            ];
            if bx[1] > bx[0] && bx[3] > bx[2] && beats(bx, *lo_z, *hi_z) {
                stack.push(bx);
            }
        }
    }
    while let Some(bx) = stack.pop() {
        if work.get() >= Z_WORK {
            tracing::warn!("#9670: the box of a carried stock can be short in Z: a cusp between two grid lines was not read");
            break;
        }
        if !beats(bx, *lo_z, *hi_z) {
            continue;
        }
        let (mx, my) = (0.5 * (bx[0] + bx[1]), 0.5 * (bx[2] + bx[3]));
        probe_z(history, mx, my, &work, lo_z, hi_z);
        if bx[1] - bx[0] <= MIN_CELL && bx[3] - bx[2] <= MIN_CELL {
            continue;
        }
        if beats(bx, *lo_z, *hi_z) {
            for q in [[bx[0], mx, bx[2], my], [mx, bx[1], bx[2], my], [bx[0], mx, my, bx[3]], [mx, bx[1], my, bx[3]]] {
                if q[1] > q[0] && q[3] > q[2] {
                    stack.push(q);
                }
            }
        }
    }
}

/// Can metal in the cell stand past the two heights, inside the blank?
///
/// Each cut only brings the two limits closer. So the first cut that brings them in answers for
/// all cuts, and the rest is not read (#10188): `ender` keeps its number.
fn can_beat<'a>(passes: impl Iterator<Item = (usize, &'a ZPass<'a>)>, bx: [f64; 4], (lo_z, hi_z): (f64, f64), (b0_z, b1_z): (f64, f64), ender: &Cell<usize>) -> bool {
    let past = |top_cap: f64, bot_floor: f64| (hi_z < b1_z - Z_CLOSE && top_cap > hi_z + Z_CLOSE) || (lo_z > b0_z + Z_CLOSE && bot_floor < lo_z - Z_CLOSE);
    let (mut top_cap, mut bot_floor) = (b1_z, b0_z);
    for (i, p) in passes {
        let (tc, bf) = p.bound_over(bx);
        if let Some(t) = tc {
            top_cap = top_cap.min(t);
        }
        if let Some(f) = bf {
            bot_floor = bot_floor.max(f);
        }
        if !past(top_cap, bot_floor) {
            ender.set(i);
            return false;
        }
    }
    past(top_cap, bot_floor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{ArcMove, ArcPlane, Move};
    use crate::geo2d::Point2;
    use crate::stock_sim::cut::SimOp;
    use crate::stock_sim::{CarriedStock, Dexel};

    /// The limit of a helix is over the metal at each place of it. With the height of its
    /// lower end, it was up to 3.2 mm under the metal, and a cell with a cusp was left out.
    #[test]
    fn the_limit_of_a_helix_is_over_its_metal() {
        let arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
        let helix = Move { arc, ..Move::new(MoveKind::Feed, Point3::new(5.0, 0.0, 10.0), Point3::new(-5.0, 0.0, 6.0), Some(600.0)) };
        for ball in [false, true] {
            let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.375).expect("block"), 0.0));
            stock.simulate(&[SimOp { moves: &[helix], radius: 3.0, ball, cone: None, corner: None }]).expect("cut");
            let body = stock.into_body().expect("body");
            let history = body.dex.history.as_ref().expect("record");
            let pass = history.cuts.iter().find_map(ZPass::from_cut).expect("a pass");
            let (mut read, mut lowest) = (0, f64::INFINITY);
            for (x, y) in (0..40).flat_map(|i| (0..40).map(move |j| (-9.7 + 0.5 * f64::from(i), -9.7 + 0.5 * f64::from(j)))) {
                let (Some(cap), _) = pass.bound_over([x - 0.01, x + 0.01, y - 0.01, y + 0.01]) else { continue };
                let top = history.spans(x, y).expect("read").last().expect("metal").1;
                assert!(cap >= top - 1e-6, "ball {ball}, ({x}, {y}): the limit {cap} is under the metal {top}");
                (read, lowest) = (read + 1, lowest.min(cap));
            }
            assert!(read > 200 && lowest < 7.0, "{read} places, the lowest limit is {lowest}");
        }
    }
}
