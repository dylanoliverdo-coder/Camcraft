//! The holes of a V-carve region that are lower than the land round them
//! (#9123). The top face of a part with an engraved letter is the land
//! less the letter: a carve of that face goes round the letter and does
//! not cut it. The ground round a raised letter is the same region, and
//! its carve is a correct job. The model tells the two apart: in the hole
//! there is a floor under the land, or material over it.
//!
//! Only a land at the top plane is judged. The picked outline of an
//! engraved letter is the floor of the letter, and the ground round
//! letters whose tops are the top plane is under it: neither is a land.
//!
//! Provenance: our own reading of up-facing facets over the overlap test
//! of `geo2d::overlap`; no vendor material consulted.

use crate::geo2d::overlap::{bounds, triangle_overlaps_ring};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Triangle;

/// A height closer to the top plane than this is level with it, mm.
const LEVEL: f64 = 0.01;
/// The slack of the overlap test on the outline of a hole, mm.
const EDGE: f64 = 1e-3;

/// The note of a path that goes round a lower shape. [`goes_round_recess`]
/// finds it again.
pub const RECESS_NOTE: &str = "V-carve: the path goes round a shape that is lower than the picked face, and does not cut that shape";

/// Whether the notes of a path have the [`RECESS_NOTE`].
#[must_use]
pub fn goes_round_recess(notes: &[String]) -> bool {
    notes.iter().any(|n| n == RECESS_NOTE)
}

/// Whether `region` is a land at `top` with a hole that has a floor under
/// the land and no material over it. `facets` are the part, wound outward,
/// in the frame of `region`. A blind hole, a pocket and a countersink are
/// lower shapes too; a plain through hole has no floor and is not one.
#[must_use]
pub fn has_recess(region: &Region, facets: &[Triangle], top: f64) -> bool {
    let holes: Vec<&Loop> = region.loops().iter().filter(|l| !l.is_ccw()).collect();
    if holes.is_empty() || !top.is_finite() {
        return false;
    }
    let up: Vec<Seen> = facets.iter().filter_map(Seen::of).collect();
    let land = |s: &Seen| s.low >= top - LEVEL && s.high <= top + LEVEL && region.contains(s.centre());
    up.iter().any(land) && holes.iter().any(|hole| is_recess(hole.points(), &up, top))
}

/// Whether the hole `ring` has a floor under `top` and nothing over it.
fn is_recess(ring: &[Point2], up: &[Seen], top: f64) -> bool {
    let (lo, hi) = bounds(ring);
    let mut floor = false;
    for s in up {
        let (over, under) = (s.high > top + LEVEL, s.low < top - LEVEL);
        // A facet that can change nothing is not measured.
        if !(over || under && !floor) || !s.meets(lo, hi) || !triangle_overlaps_ring(&s.at, ring, EDGE) {
            continue;
        }
        if over {
            return false;
        }
        floor = true;
    }
    floor
}

/// A facet that faces up, seen from above.
struct Seen {
    at: [Point2; 3],
    low: f64,
    high: f64,
}

impl Seen {
    fn of(t: &Triangle) -> Option<Self> {
        let n = t.normal();
        if !(n.is_finite() && n.z > 1e-6) {
            return None;
        }
        let at = [t.a, t.b, t.c].map(|p| Point2::new(p.x, p.y));
        Some(Seen { at, low: t.a.z.min(t.b.z).min(t.c.z), high: t.a.z.max(t.b.z).max(t.c.z) })
    }

    fn centre(&self) -> Point2 {
        let [a, b, c] = &self.at;
        Point2::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0)
    }

    fn meets(&self, lo: Point2, hi: Point2) -> bool {
        let (l, h) = bounds(&self.at);
        l.x <= hi.x && h.x >= lo.x && l.y <= hi.y && h.y >= lo.y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    const TOP: f64 = 10.0;

    fn square(half: f64) -> Loop {
        let ring = [(-half, -half), (half, -half), (half, half), (-half, half)];
        Loop::new(ring.map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop")
    }

    /// The square rings of the half sizes `halves`, nested by turns.
    fn rings(halves: &[f64]) -> Region {
        Region::new(halves.iter().map(|&h| square(h)).collect()).expect("region")
    }

    fn flat(region: &Region, z: f64) -> Vec<Triangle> {
        let at = |p: Point2| Point3::new(p.x, p.y, z);
        region.triangles().expect("triangles").into_iter().map(|[a, b, c]| Triangle::new(at(a), at(b), at(c))).collect()
    }

    /// A 20 mm land at [`TOP`] with a 6 mm square in it at `z`.
    fn with_square(z: f64) -> Vec<Triangle> {
        let mut f = flat(&rings(&[10.0, 3.0]), TOP);
        f.extend(flat(&rings(&[3.0]), z));
        f
    }

    #[test]
    fn a_floor_in_the_hole_is_a_recess_and_a_raised_top_is_not() {
        let land = rings(&[10.0, 3.0]);
        assert!(has_recess(&land, &with_square(TOP - 0.2), TOP), "engraved");
        assert!(!has_recess(&land, &with_square(TOP + 0.2), TOP), "raised");
        assert!(!has_recess(&land, &with_square(TOP), TOP), "level");
        assert!(!has_recess(&land, &with_square(TOP - 0.009), TOP), "in the noise of the land");
        assert!(!has_recess(&land, &flat(&land, TOP), TOP), "a through hole");
        assert!(!has_recess(&rings(&[10.0]), &with_square(TOP - 0.2), TOP), "a region with no hole");
    }

    #[test]
    fn an_engraved_o_is_a_recess_with_or_without_its_island() {
        let mut f = flat(&rings(&[10.0, 3.0]), TOP);
        f.extend(flat(&rings(&[3.0, 1.0]), TOP - 0.2));
        f.extend(flat(&rings(&[1.0]), TOP));
        assert!(has_recess(&rings(&[10.0, 3.0]), &f, TOP));
        assert!(has_recess(&rings(&[10.0, 3.0, 1.0]), &f, TOP));
        // The outline of the O itself: its floor is no land.
        assert!(!has_recess(&rings(&[3.0, 1.0]), &f, TOP));
    }

    #[test]
    fn a_countersink_is_a_recess() {
        let mut f = flat(&rings(&[10.0, 3.0]), TOP);
        let ring = |h: f64, z: f64| [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point3::new(x, y, z));
        let (rim, bore) = (ring(3.0, TOP), ring(1.0, TOP - 2.0));
        for i in 0..4 {
            let j = (i + 1) % 4;
            f.push(Triangle::new(rim[i], rim[j], bore[j]));
            f.push(Triangle::new(rim[i], bore[j], bore[i]));
        }
        assert!(has_recess(&rings(&[10.0, 3.0]), &f, TOP));
    }

    #[test]
    fn a_land_that_is_not_at_top_is_not_judged() {
        let land = rings(&[10.0, 3.0]);
        assert!(!has_recess(&land, &with_square(TOP - 0.2), TOP + 1.0), "Top over the land");
        assert!(!has_recess(&land, &with_square(TOP + 1.0), TOP + 1.0), "Top at the raised square");
        assert!(!has_recess(&land, &with_square(TOP - 0.2), f64::NAN));
    }

    #[test]
    fn the_note_is_found_again() {
        assert!(goes_round_recess(&["other".into(), RECESS_NOTE.into()]));
        assert!(!goes_round_recess(&["other".into()]));
    }
}
