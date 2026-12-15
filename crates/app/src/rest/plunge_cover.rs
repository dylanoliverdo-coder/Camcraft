//! Continuous second reading for an indexed feed plunge that the conservative
//! cell grid cannot settle. Only earlier flat contour feeds in the current
//! setup are evidence. No grid centre, later move or rapid earns credit.

use crate::cl::{Move, MoveKind};
use crate::geo2d::{Point2, point_segment_distance};

// Require a positive margin. Refuse extreme coordinates, tangency and
// unresolved subdivisions. This guard only shrinks the accepted region.
const MARGIN: f64 = 1e-6;

fn bounded(m: &Move) -> bool {
    m.axis.is_none() && m.rotary.is_none() && m.arc.is_none() && m.is_finite()
        && [m.from, m.to].iter().all(|p| p.x.abs().max(p.y.abs()).max(p.z.abs()) < 1e6)
}

/// A level straight pass sweeps a convex capsule. A square lies in that
/// capsule if all four corners do. Tiles may use different passes. Ignore
/// a tile only if even its nearest point lies outside the incoming disc.
fn covered(
    xy: Point2, radius: f64, lines: &[(Point2, Point2)], prior_r: f64,
    center: Point2, half: f64, depth: u8, budget: &mut usize,
) -> bool {
    let dx = ((center.x - xy.x).abs() - half).max(0.);
    let dy = ((center.y - xy.y).abs() - half).max(0.);
    if dx.hypot(dy) > radius + MARGIN {
        return true;
    }
    if *budget < lines.len() {
        return false;
    }
    *budget -= lines.len();
    let corners = |h| [
        Point2::new(center.x - h, center.y - h), Point2::new(center.x - h, center.y + h),
        Point2::new(center.x + h, center.y - h), Point2::new(center.x + h, center.y + h),
    ];
    if lines.iter().any(|&(a, b)| corners(half).iter().all(|&q|
        point_segment_distance(q, a, b) < prior_r - MARGIN))
    {
        return true;
    }
    depth > 0 && corners(half * 0.5).iter().all(|&q|
        covered(xy, radius, lines, prior_r, q, half * 0.5, depth - 1, budget))
}

pub(super) fn backed(m: &Move, radius: f64, limit: f64, earlier: &[Move], prior_r: f64) -> bool {
    if m.kind != MoveKind::Plunge || !bounded(m) || m.from.x != m.to.x || m.from.y != m.to.y
        || m.from.z <= m.to.z || ![radius, limit, prior_r].iter().all(|&v| v > MARGIN && v < 1e5)
    {
        return false;
    }
    let xy = Point2::new(m.to.x, m.to.y);
    let lines: Vec<_> = earlier.iter().filter_map(|cut| {
        if cut.kind != MoveKind::Feed || !bounded(cut) || cut.from.z != cut.to.z
            || cut.to.z >= m.to.z + limit - MARGIN
        {
            return None;
        }
        let a = Point2::new(cut.from.x, cut.from.y);
        let b = Point2::new(cut.to.x, cut.to.y);
        (a != b && point_segment_distance(xy, a, b) < radius + prior_r).then_some((a, b))
    }).collect();
    let mut budget = 1_000_000;
    !lines.is_empty() && covered(xy, radius, &lines, prior_r, xy, radius, 14, &mut budget)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    fn line(y: f64, z: f64) -> Move {
        Move::new(MoveKind::Feed, Point3::new(-6., y, z), Point3::new(6., y, z), Some(100.))
    }

    fn dive() -> Move {
        Move::new(MoveKind::Plunge, Point3::new(0., 0., 4.), Point3::new(0., 0., -3.), Some(80.))
    }

    #[test]
    fn narrow_clearance_can_be_proven_across_a_coarse_cell() {
        let m = dive();
        assert!(backed(&m, 2., 1., &[line(0.99, -2.1)], 3.));
        assert!(backed(&m, 2., 1., &[line(-1., -2.1), line(1., -2.1)], 1.25));
    }

    #[test]
    fn full_stock_uncut_rim_ridge_and_shallow_prior_stay_held() {
        let m = dive();
        assert!(!backed(&m, 2., 1., &[], 3.));
        assert!(!backed(&m, 2., 1., &[line(1.001, -3.)], 3.));
        assert!(!backed(&m, 2., 1., &[line(-1.2501, -3.), line(1.2501, -3.)], 1.25));
        assert!(!backed(&m, 2., 1., &[line(0., -1.999)], 3.));
        assert!(!backed(&m, 2., 1., &[line(1., -3.)], 3.)); // tangency
    }

    #[test]
    fn other_motion_or_unmeasured_limits_are_not_credited() {
        let m = dive();
        let mut cut = line(0., -3.);
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            assert!(!backed(&m, 2., invalid, &[cut], 3.));
            assert!(!backed(&m, invalid, 1., &[cut], 3.));
            assert!(!backed(&m, 2., 1., &[cut], invalid));
        }
        let mut wrong = m;
        wrong.kind = MoveKind::Rapid;
        assert!(!backed(&wrong, 2., 1., &[cut], 3.));
        wrong = m;
        wrong.to.x += 0.01;
        assert!(!backed(&wrong, 2., 1., &[cut], 3.));
        cut.to.z = -3.1;
        assert!(!backed(&m, 2., 1., &[cut], 3.));
        cut = line(0., -3.);
        cut.kind = MoveKind::Rapid;
        assert!(!backed(&m, 2., 1., &[cut], 3.));
    }
}
