//! Provenance: original rule for #6535 - a Bore op bores the counterbore ring
//! that opens at the hole's mouth; plain cylinder geometry, no outside source.

use crate::drilling::{Counterbore, Hole};

/// Replace each stepped hole of a Bore op's fresh list by its counterbore
/// ring when the ring opens at the mouth (the narrow bore is left to a
/// Drill op). A stepped hole whose ring is at the far end, or that has
/// none to read, leaves the list and is named instead: boring "the hole"
/// would miss the ring (the `counterbore fold` refusal). Answers one
/// sentence per ring taken and one per hole left out, in list order.
/// Is `c` the ring of the stepped hole `h`: on its axis, over its narrow bore?
pub(super) fn ring_of(h: &Hole, c: &Counterbore) -> bool {
    (h.xy.x - c.xy.x).abs() <= 0.05 && (h.xy.y - c.xy.y).abs() <= 0.05 && (h.radius - c.hole_radius).abs() <= 1e-6
}

pub(super) fn take_rings(holes: &mut Vec<Hole>, rings: &[Counterbore]) -> (Vec<String>, Vec<String>) {
    let (mut taken, mut left) = (Vec::new(), Vec::new());
    let near = ring_of;
    let mut kept = Vec::with_capacity(holes.len());
    for h in holes.drain(..) {
        if !h.stepped {
            kept.push(h);
            continue;
        }
        let ring = rings.iter().find(|c| near(&h, c));
        match ring {
            Some(c) if c.at_mouth && c.floor_z < c.entry_z => {
                taken.push(format!(
                    "the {:.3} mm counterbore at ({:.3}, {:.3}) is {:.3} mm deep over the {:.3} mm hole: bored as its own hole",
                    2.0 * c.radius,
                    c.xy.x,
                    c.xy.y,
                    c.entry_z - c.floor_z,
                    2.0 * c.hole_radius
                ));
                kept.push(Hole { xy: c.xy, radius: c.radius, entry_z: c.entry_z, floor_z: c.floor_z, through: false, stepped: false });
            }
            Some(c) => left.push(format!(
                "the {:.3} mm hole at ({:.3}, {:.3}) has a {:.3} mm ring that does not open at its mouth: a Bore from this side would miss it - machine it from the other side's setup",
                2.0 * c.hole_radius,
                h.xy.x,
                h.xy.y,
                2.0 * c.radius
            )),
            None => left.push(format!(
                "the {:.3} mm hole at ({:.3}, {:.3}) is stepped and its ring could not be read: a Bore would miss the ring",
                2.0 * h.radius,
                h.xy.x,
                h.xy.y
            )),
        }
    }
    *holes = kept;
    (taken, left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;

    fn hole(stepped: bool) -> Hole {
        Hole { xy: Point2::new(1.0, 2.0), radius: 2.5, entry_z: 10.0, floor_z: 0.0, through: true, stepped }
    }

    fn ring(at_mouth: bool) -> Counterbore {
        Counterbore { xy: Point2::new(1.0, 2.0), radius: 4.5, entry_z: 10.0, floor_z: 5.0, hole_radius: 2.5, at_mouth }
    }

    #[test]
    fn a_ring_at_the_mouth_replaces_its_stepped_hole() {
        let mut holes = vec![hole(false), hole(true)];
        let (taken, left) = take_rings(&mut holes, &[ring(true)]);
        assert_eq!((taken.len(), left.len()), (1, 0));
        assert_eq!(holes.len(), 2);
        assert_eq!((holes[1].radius, holes[1].floor_z, holes[1].stepped, holes[1].through), (4.5, 5.0, false, false));
        assert_eq!(holes[0].radius, 2.5, "a plain hole passes untouched");
    }

    #[test]
    fn a_far_end_ring_and_an_unread_ring_leave_the_list_named() {
        let mut holes = vec![hole(true)];
        let (taken, left) = take_rings(&mut holes, &[ring(false)]);
        assert!(holes.is_empty() && taken.is_empty());
        assert!(left[0].contains("does not open at its mouth"), "{left:?}");
        let mut holes = vec![hole(true)];
        let (_, left) = take_rings(&mut holes, &[]);
        assert!(holes.is_empty() && left[0].contains("could not be read"), "{left:?}");
    }
}
