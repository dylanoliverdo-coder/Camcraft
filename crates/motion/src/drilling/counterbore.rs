//! Provenance: original read of the wide ring a Z-stepped fold drops (#6535); plain
//! cylinder-wall geometry, no outside source.

use super::hole::Hole;
use super::recognize::analyze;
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// The widest wall of a folded Z-stepped hole (`merge_z` keeps it).
#[derive(Clone, Copy, Debug)]
pub(super) struct Wide {
    pub(super) xy: Point2,
    pub(super) radius: f64,
    pub(super) entry_z: f64,
    pub(super) floor_z: f64,
}

impl Wide {
    pub(super) fn of(h: &Hole) -> Self {
        Wide { xy: h.xy, radius: h.radius, entry_z: h.entry_z, floor_z: h.floor_z }
    }
}

/// Whether `b` replaces `a` as the widest wall. Equal radii (within
/// the fit noise) go to the higher wall, so the pick never depends on
/// the order the walls were found in (#6535).
pub(super) fn wider(a: &Wide, b: &Wide) -> bool {
    let d = b.radius - a.radius;
    d > super::recognize::FIT_TOL || (d >= -super::recognize::FIT_TOL && b.entry_z > a.entry_z)
}

/// The wide ring of a stepped hole, read in the same frame as
/// [`super::recognize`]: the recognised hole keeps the narrow wall only,
/// so the ring would otherwise be lost (#6535).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counterbore {
    /// The stepped hole's axis.
    pub xy: Point2,
    /// The ring's radius.
    pub radius: f64,
    /// The ring's top (its mouth, when `at_mouth`).
    pub entry_z: f64,
    /// The ring's floor: the step down to the narrow bore.
    pub floor_z: f64,
    /// The narrow bore's radius.
    pub hole_radius: f64,
    /// True when the ring opens at the hole's mouth (a tool coming
    /// down the axis meets it first). False for a ring at the far end
    /// or an inner groove: only the other side of the part reaches it.
    pub at_mouth: bool,
}

impl Counterbore {
    pub(super) fn new(hole: &Hole, w: Wide) -> Self {
        Counterbore {
            xy: w.xy,
            radius: w.radius,
            entry_z: w.entry_z,
            floor_z: w.floor_z,
            hole_radius: hole.radius,
            at_mouth: (w.entry_z - hole.entry_z).abs() <= 1e-6,
        }
    }
}

/// Every counterbore ring of a mesh, one per stepped hole that
/// `recognize` lists. A degenerate mesh gives none.
#[must_use]
pub fn recognize_counterbores(tris: &[Triangle]) -> Vec<Counterbore> {
    analyze(tris).2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(radius: f64, entry_z: f64) -> Wide {
        Wide { xy: Point2::new(0.0, 0.0), radius, entry_z, floor_z: entry_z - 2.0 }
    }

    #[test]
    fn equal_radii_go_to_the_higher_wall_in_either_order() {
        let (top, back) = (w(4.5, 10.0), w(4.5, 2.0));
        assert!(wider(&back, &top), "the mouth ring wins over the back ring");
        assert!(!wider(&top, &back), "and keeps it, whichever was seen first");
        assert!(wider(&w(4.5, 10.0), &w(4.6, 2.0)), "a clearly wider wall still wins");
        assert!(!wider(&w(4.6, 2.0), &w(4.5, 10.0)));
    }
}
