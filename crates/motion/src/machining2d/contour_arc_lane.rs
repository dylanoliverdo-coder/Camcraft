//! Is the lane of a wall-side arc entry open? Read from the posted cuts
//! (#9038).
//!
//! A ring that starts in a later depth band has no record of the arcs of
//! the bands above. The tool cuts at most one stepdown on an arc where it
//! already stood over each point of that arc, no more than one stepdown
//! higher: then the whole tool disc is open there. A lane that only other
//! cuts opened together does not count, so an error costs an extra pass and
//! never a deep one.
//!
//! Provenance: our own axial engagement law over the swept disc of a flat
//! tool (plane geometry); no vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::entry_arc::ArcLead;
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::contour::ContourParams;

/// Chord error at which a posted arc is read back (mm).
const CHORD: f64 = 5e-4;
/// How near an earlier tool center passed to count as the same place (mm).
/// An oblique arc is posted as chords that stand off it by the job's
/// tolerance (0.01 by default), and a rest thinner than this is no cut. A
/// coarser tolerance finds fewer lanes open: extra passes.
const NEAR: f64 = 0.012;
/// Distance along the arc between two places that are read (mm).
const GAP: f64 = 0.1;

/// The top of the stock that can stand in the lane of a wall-side arc: the
/// material's top at the entry, or the stock's own top where it is higher.
/// The application leaves `material_top` empty with stock over Top Z in two
/// states: the stock is not higher than the plunge height, or the frame is
/// tilted. No rapid runs over the clearance plane, so a higher top reads as it.
pub(super) fn stock_ceiling(p: &ContourParams) -> f64 {
    let top = p.entry_top();
    p.links.approach.stock_top.filter(|s| s.is_finite()).map_or(top, |s| top.max(s.min(p.clearance_z)))
}

/// The top that the rapid down to the arc stops over. Only a tilted frame
/// reads the stock's own top (#4131). An upright one keeps the entry's top:
/// the application finds the carried stock by the dive of that rapid (#1559),
/// so a higher stop would hide the stock from it.
pub(super) fn rapid_top(p: &ContourParams) -> f64 {
    if p.links.approach.rapid_at_stock_cap { stock_ceiling(p) } else { p.entry_top() }
}

/// The plane of the rapid across to the arc's start: `hop_z`, or over the
/// stock where that stands higher (#8810).
pub(super) fn lift_plane(p: &ContourParams, hop_z: f64) -> f64 {
    super::start_plane::carried_hop(stock_ceiling(p), p.links.approach.plunge_height, p.clearance_z, hop_z)
}

/// Whether the cuts in `moves` let the tool run down `arc`, from `z_top`
/// over its start to `(e2, z)`, with at most one `stepdown` of stock under
/// it. The stock stands at `stock_top` where nothing cut.
pub(super) fn lane_open(moves: &[Move], arc: &ArcLead, e2: Point2, z: f64, stock_top: f64, stepdown: f64) -> bool {
    let (dx, dy) = (e2.x - arc.start.x, e2.y - arc.start.y);
    let len = dx.hypot(dy);
    if ![len, z, arc.top, arc.radius, stock_top, stepdown].iter().all(|v| v.is_finite()) || len <= 0.0 || arc.radius <= 0.0 {
        return false;
    }
    let cuts = near(moves, arc.start, e2);
    // The arc is tangent to the cut plane at `e2`. The places are equal steps
    // along it: equal steps in XY pass over the steep part at its start.
    let sweep = (len / arc.radius).clamp(0.0, 1.0).asin();
    let n = (arc.radius * sweep / GAP).ceil().clamp(1.0, 1e5) as usize;
    (0..=n).all(|k| {
        let a = sweep * (1.0 - k as f64 / n as f64);
        let t = 1.0 - (arc.radius * a.sin() / len).clamp(0.0, 1.0);
        let on_arc = z + arc.radius * (1.0 - a.cos());
        let lim = on_arc.min(arc.top) + stepdown;
        let q = Point3::new(arc.start.x + dx * t, arc.start.y + dy * t, lim);
        stock_top <= lim + 1e-6 || cuts.iter().any(|&(a, b)| stood(a, b, q))
    })
}

/// The segments of the posted cuts that come near the line `s -> e`.
fn near(moves: &[Move], s: Point2, e: Point2) -> Vec<(Point3, Point3)> {
    let (lo, hi) = (Point2::new(s.x.min(e.x) - NEAR, s.y.min(e.y) - NEAR), Point2::new(s.x.max(e.x) + NEAR, s.y.max(e.y) + NEAR));
    moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .flat_map(|m| m.segments3(CHORD))
        .filter(|(a, b)| a.x.min(b.x) <= hi.x && a.x.max(b.x) >= lo.x && a.y.min(b.y) <= hi.y && a.y.max(b.y) >= lo.y)
        .collect()
}

/// Did the tool center go through `q`, or straight under it, on `a -> b`?
fn stood(a: Point3, b: Point3, q: Point3) -> bool {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let flat = dx * dx + dy * dy;
    let along = |num: f64, den: f64| if den > 0.0 { (num / den).clamp(0.0, 1.0) } else { 1.0 };
    let off = |t: f64| (a.x + dx * t - q.x, a.y + dy * t - q.y, a.z + dz * t - q.z);
    let dot = (q.x - a.x) * dx + (q.y - a.y) * dy;
    // Straight under: a dive has no length in XY and counts at its low end.
    let low = if flat > 0.0 { along(dot, flat) } else if b.z <= a.z { 1.0 } else { 0.0 };
    let (x, y, h) = off(low);
    if x.hypot(y) <= NEAR && h <= 0.0 {
        return true;
    }
    // Through it: on a steep arc the height of a chord says little.
    let (x, y, h) = off(along(dot + (q.z - a.z) * dz, flat + dz * dz));
    x.hypot(y).hypot(h) <= NEAR
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::entry_arc::{arc_lead, push_arc_lead};

    const E: Point2 = Point2 { x: 0.0, y: 0.0 };

    fn lead(dir: Point2, z_top: f64, z: f64, r: f64) -> ArcLead {
        arc_lead(E, dir, z_top, z, r, 0.01, |_, _| true).unwrap()
    }

    /// A path whose tool ran down each `(top, z)` with an arc of radius `r`.
    fn cut(dir: Point2, r: f64, levels: &[(f64, f64)]) -> PathBuilder {
        let mut b = PathBuilder::new(Point3::new(50.0, 50.0, 40.0));
        for &(top, z) in levels {
            push_arc_lead(&mut b, &lead(dir, top, z, r), 40.0, top, 500.0, 100.0);
            b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 40.0), None);
        }
        b
    }

    /// The arc from Z20 to Z15 in stock to Z25, stepdown 5.
    fn open(b: &PathBuilder, dir: Point2, r: f64) -> bool {
        lane_open(b.moves(), &lead(dir, 20.0, 15.0, r), E, 15.0, 25.0, 5.0)
    }

    #[test]
    fn the_same_arc_one_step_up_opens_the_lane_on_each_axis_and_oblique() {
        for dir in [(1.0, 0.0), (0.0, -1.0), (0.6, 0.8)].map(|(x, y)| Point2::new(x, y)) {
            for r in [5.0, 6.0, 10.0] {
                assert!(open(&cut(dir, r, &[(25.0, 20.0)]), dir, r), "{dir:?} R{r}");
                assert!(!open(&cut(dir, r, &[]), dir, r), "{dir:?} R{r}: nothing cut");
            }
        }
    }

    #[test]
    fn a_dive_at_the_end_a_shorter_arc_and_another_lane_leave_it_shut() {
        let x = Point2::new(1.0, 0.0);
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 40.0));
        b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, 20.0), Some(100.0));
        assert!(!open(&b, x, 10.0), "one disc at the end of the arc");
        assert!(!open(&cut(x, 5.0, &[(25.0, 20.0)]), x, 10.0), "a shorter lane");
        assert!(!open(&cut(Point2::new(0.0, 1.0), 10.0, &[(25.0, 20.0)]), x, 10.0), "another side");
    }

    /// The arc is steep at its start: a flat cut that begins a little after
    /// it leaves a rim that the arc would cut more than one stepdown deep.
    #[test]
    fn an_uncut_rim_at_the_steep_start_leaves_the_lane_shut() {
        let x = Point2::new(1.0, 0.0);
        for (from, is_open) in [(-4.75, false), (-4.9, false), (-5.0, true)] {
            let mut b = PathBuilder::new(Point3::new(from, 0.0, 20.0));
            b.push(MoveKind::Feed, Point3::new(0.0, 0.0, 20.0), Some(500.0));
            assert_eq!(open(&b, x, 5.0), is_open, "a cut from {from}");
        }
    }

    #[test]
    fn a_rapid_opens_nothing_and_an_arc_over_the_stock_needs_nothing() {
        let x = Point2::new(1.0, 0.0);
        let mut b = PathBuilder::new(Point3::new(-20.0, 0.0, 16.0));
        b.push(MoveKind::Rapid, Point3::new(20.0, 0.0, 16.0), None);
        assert!(!open(&b, x, 10.0));
        assert!(lane_open(&[], &lead(x, 20.0, 15.0, 10.0), E, 15.0, 20.0, 5.0));
    }
}
