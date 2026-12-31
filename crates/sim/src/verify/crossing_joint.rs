//! Law (a)'s joint rule for the verifier (#7035): two chord ends a
//! fraction of a micron apart read as one vertex where the walks only
//! touch there; the orientation and segment-distance predicates of
//! O'Rourke, "Computational Geometry in C" (public material), our own
//! band. The generators' crossing checks never read it (`crossing`'s
//! `crossed_pairs` keeps the exact law): only `verify_crossed_pairs`.

use super::laws::dist2_seg;
use crate::geo2d::Point2;

/// The share of the verifier's gouge tolerance (`chord_tol`) by which two
/// chord ends may stand apart and still be one vertex (#7035): 0.1, so a
/// joint is one vertex only where it is ten times closer than any
/// deviation the gouge law accepts - 1 um at the operation layer's
/// 0.01 mm. A planner that seats two passes on one point of a region
/// boundary can land them a fraction of a micron apart; the chord that
/// leaves the later one then "crosses" the first chord of the earlier
/// one a few microns from that point, over floor both already cut.
pub const VERTEX_SNAP_SHARE: f64 = 0.1;

/// One chord end for the joint rule: the end, the chord's other end, and
/// the walk's far point past the end (`None`: no joined walk there).
pub(super) type End = (Point2, Point2, Option<Point2>);

/// The joint rule for a chord pair: some end of A and some end of B meet
/// it ([`walks_touch`]). Then the pair only touches at that joint, as an
/// exactly shared vertex does: moving B by no more than `snap` puts both
/// on one vertex.
pub(super) fn joint_touch(ends_a: [End; 2], ends_b: [End; 2], snap: f64) -> bool {
    ends_a.iter().any(|&ea| ends_b.iter().any(|&eb| walks_touch(ea, eb, snap)))
}

/// The joint rule for one pair of ends. True only when all hold:
/// - the ends stand within `snap` of each other;
/// - each end has a joined walk past it;
/// - each of the four rays out of the joint's midpoint (to the chord's
///   other end and to the walk's far point) is longer than two snaps;
/// - no ray of one walk comes within `snap` of a ray of the other: no far
///   point within `snap` of the other walk's ray segment, and no angle
///   gap that, times the shorter ray, is `snap` or less (a ray nearly
///   along the other walk reads its side by less than the joint's own
///   displacement, so its side is not known);
/// - B's two rays lie in one sector of A's two rays: the walks do not
///   pass through each other.
///
/// Every other case keeps the exact reading.
fn walks_touch((p, u, w): End, (q, v, x): End, snap: f64) -> bool {
    let (Some(w), Some(x)) = (w, x) else { return false };
    // NaN-safe: a non-finite distance never reads near; a non-finite
    // snap leaves no ray long enough below.
    let d = (p.x - q.x).hypot(p.y - q.y);
    if d.is_nan() || d > snap {
        return false;
    }
    let m = Point2::new(0.5 * (p.x + q.x), 0.5 * (p.y + q.y));
    let len = |t: Point2| (t.x - m.x).hypot(t.y - m.y);
    let (rays_a, rays_b) = ([u, w], [v, x]);
    if !rays_a.iter().chain(&rays_b).all(|&t| len(t) > 2.0 * snap) {
        return false;
    }
    let ang = |t: Point2| (t.y - m.y).atan2(t.x - m.x);
    let snap2 = snap * snap;
    for &ta in &rays_a {
        for &tb in &rays_b {
            let gap = (ang(ta) - ang(tb)).rem_euclid(std::f64::consts::TAU);
            let gap = gap.min(std::f64::consts::TAU - gap);
            let near = dist2_seg(tb, m, ta) <= snap2 || dist2_seg(ta, m, tb) <= snap2;
            let swing = gap * len(ta).min(len(tb));
            if near || swing.is_nan() || swing <= snap {
                return false;
            }
        }
    }
    // A's two rays cut the turn into two sectors; B's walk passes through
    // A's where its two rays stand in different sectors.
    let turn = |t: Point2| (ang(t) - ang(u)).rem_euclid(std::f64::consts::TAU);
    let span = turn(w);
    (turn(v) < span) == (turn(x) < span)
}
