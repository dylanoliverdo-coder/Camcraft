//! The highest part face a Z drill's cone can reach at its holes (#7188), from machine-tool handbook point geometry.
//!
//! #3451 capped the axial cone check at the part top: stock above the part
//! is not a finished wall. A hole whose mouth stands below that top (on a
//! step, beside an island) was still read from the part top, so a spot whose
//! cone stays inside the hole at its mouth was held. The cap here is the
//! highest vertex of every source facet that comes within the tool's
//! nominal radius of a hole's axis, the highest wall the tool can meet over
//! that hole. A hole's stated `entry_z` can only raise that cap - the
//! declared hole's own rim is a wall too (#1057's containment law) - so a
//! mistyped mouth cannot clear a real wall cut.

use super::*;

/// A margin on the tool's reach, mm: a facet that only grazes the cutter's
/// rim still caps the cone.
const REACH_MARGIN: f64 = 1e-3;

/// The cone cap of a Z drill over `holes`, for a tool of nominal `radius`:
/// the highest facet vertex within reach of any hole's axis, or its stated
/// `entry_z` where that is higher. Falls back to
/// `part_top` - the #3451 reading - when a hole has no facet within reach, a
/// reached facet or an input is not finite, or the cap would rise above it.
pub(super) fn drill_rim_top(holes: &[Hole], radius: f64, facets: &[Triangle], part_top: f64) -> f64 {
    let reach = radius + REACH_MARGIN;
    if !reach.is_finite() || reach <= 0.0 || holes.is_empty() {
        return part_top;
    }
    let mut cap = f64::NEG_INFINITY;
    for hole in holes {
        if !(hole.xy.x.is_finite() && hole.xy.y.is_finite() && hole.entry_z.is_finite()) {
            return part_top;
        }
        let mut top = f64::NEG_INFINITY;
        for facet in facets {
            let [a, b, c] = [facet.a, facet.b, facet.c];
            if ![a, b, c].iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
                return part_top;
            }
            let high = a.z.max(b.z).max(c.z);
            if high > top && reaches(hole.xy, reach, [a, b, c]) {
                top = high;
            }
        }
        if top == f64::NEG_INFINITY {
            return part_top;
        }
        cap = cap.max(top).max(hole.entry_z);
    }
    if cap.is_finite() && cap <= part_top { cap } else { part_top }
}

/// The facet's XY footprint comes within `reach` of `centre`: the centre
/// lies inside it, or one of its edges passes within `reach`.
fn reaches(centre: Point2, reach: f64, [a, b, c]: [Point3; 3]) -> bool {
    let p = [Point2::new(a.x, a.y), Point2::new(b.x, b.y), Point2::new(c.x, c.y)];
    let cross = |u: Point2, v: Point2| (v.x - u.x) * (centre.y - u.y) - (v.y - u.y) * (centre.x - u.x);
    let s = [cross(p[0], p[1]), cross(p[1], p[2]), cross(p[2], p[0])];
    let inside = s.iter().all(|&d| d >= 0.0) || s.iter().all(|&d| d <= 0.0);
    inside || (0..3).any(|k| segment_distance(centre, p[k], p[(k + 1) % 3]) <= reach)
}

/// Distance from `q` to the segment `u`-`v`; a zero-length segment reads as its point.
fn segment_distance(q: Point2, u: Point2, v: Point2) -> f64 {
    let (dx, dy) = (v.x - u.x, v.y - u.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((q.x - u.x) * dx + (q.y - u.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (px, py) = (u.x + t * dx - q.x, u.y + t * dy - q.y);
    (px * px + py * py).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hole(x: f64) -> Hole {
        Hole { xy: Point2::new(x, 0.0), radius: 3.0, entry_z: 10.0, floor_z: 0.0, through: true, stepped: false }
    }

    fn flat(x0: f64, x1: f64, z: f64) -> Triangle {
        Triangle::new(Point3::new(x0, -50.0, z), Point3::new(x1, -50.0, z), Point3::new(x0, 50.0, z))
    }

    #[test]
    fn a_face_in_reach_caps_the_cone_and_a_far_one_does_not() {
        let facets = [flat(-50.0, 50.0, 10.0), flat(30.0, 40.0, 15.0)];
        assert_eq!(drill_rim_top(&[hole(0.0)], 3.2, &facets, 15.0), 10.0, "the island 30 mm away is out of reach");
        assert_eq!(drill_rim_top(&[hole(27.0)], 3.2, &facets, 15.0), 15.0, "the island 3 mm away caps the cone");
        assert_eq!(drill_rim_top(&[hole(0.0), hole(27.0)], 3.2, &facets, 15.0), 15.0, "one cap reads the highest hole");
    }

    #[test]
    fn a_stated_entry_only_raises_the_cap() {
        let facets = [flat(-50.0, 50.0, 10.0)];
        let declared = Hole { entry_z: 14.0, ..hole(0.0) };
        assert_eq!(drill_rim_top(&[declared], 3.2, &facets, 15.0), 14.0, "the declared rim stands to its entry");
        let low = Hole { entry_z: 6.0, ..hole(0.0) };
        assert_eq!(drill_rim_top(&[low], 3.2, &facets, 15.0), 10.0, "a low entry never lowers the face in reach");
        let bad = Hole { entry_z: f64::NAN, ..hole(0.0) };
        assert_eq!(drill_rim_top(&[bad], 3.2, &facets, 15.0), 15.0, "a non-finite entry");
    }

    #[test]
    fn a_degenerate_reading_keeps_the_part_top() {
        let facets = [flat(-50.0, 50.0, 10.0)];
        assert_eq!(drill_rim_top(&[hole(200.0)], 3.2, &facets, 15.0), 15.0, "no facet in reach");
        assert_eq!(drill_rim_top(&[hole(0.0)], f64::NAN, &facets, 15.0), 15.0, "a non-finite tool");
        assert_eq!(drill_rim_top(&[hole(f64::NAN)], 3.2, &facets, 15.0), 15.0, "a non-finite hole");
        let bad = [flat(-50.0, 50.0, 10.0), flat(-1.0, 1.0, f64::NAN)];
        assert_eq!(drill_rim_top(&[hole(0.0)], 3.2, &bad, 15.0), 15.0, "a non-finite facet");
        assert_eq!(drill_rim_top(&[], 3.2, &facets, 15.0), 15.0, "no hole");
    }
}
