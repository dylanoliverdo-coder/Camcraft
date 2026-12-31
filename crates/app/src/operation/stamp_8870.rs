//! The scoped salt of #8870: the link from the orbit of a Helix transition
//! to the lead-in of a 2D Contour is cut one stepdown at a time. A cache
//! made before can hold that link as one feed of 8 mm with a 4 mm stepdown
//! under `OpStatus::Ok`, so it reads Stale once.
//!
//! Scope: the column that no level opened, the scope of `stamp_8835`. It has
//! its own salt, because a cache made with #8835 alone holds the deep link.
//! The lead is not read: a chain row, the legal room or a corner can take the
//! lead-in off the helix for each lead.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8835
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #8870 salt into `h` where the path can change.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if super::stamp_8835::applies(params) && !skip_salt() {
        h.write(b"contour-helix-transition-link-8870");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8870): digest as a document saved before the salt did.
    static SKIP_8870: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_8870.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::machining2d::{Lead, Side};
    use crate::machining3d::Entry3D;
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { side, entry, links, lead, .. } = &mut p {
            (*side, *entry, links.transition, *lead) = (s, e, transition, Lead::Perpendicular { length: 3.0 });
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn a_bore_side_helix_transition_with_a_perpendicular_lead_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_8870.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_8870.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let helix = Some(Entry3D::Helix);
        for e in [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Arc] {
            assert!(stale(&contour(Side::Inside, e, helix)), "{e:?}: Inside");
            assert!(!stale(&contour(Side::Outside, e, helix)), "{e:?}: the wall side flies no helix");
            assert!(!stale(&contour(Side::Inside, e, None)), "{e:?}: no helix");
        }
        assert!(!stale(&contour(Side::Inside, Entry3D::Helix, helix)), "the Helix entry opened the column");
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}
