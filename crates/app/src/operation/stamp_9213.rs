//! The scoped salt of #9213: in a hole that is turned, the helix of a lower
//! level read as one that crosses the helix above it on the same circle. It
//! was fed straight down to the steep floor of that helix and cut up to
//! 5.03 mm with a 4 mm stepdown under `OpStatus::Ok`. A cache made before
//! reads Stale once.
//!
//! Scope: each helix that the bore side of a 2D Contour flies
//! (`entry::helix_closed`), by the entry or by the transition. The deep cut
//! needs a helix on a later level (the scope of `stamp_9163`), but a first
//! helix alone can move by 0.5 micron too, so it is in the scope. The bore side
//! is a side that is not Outside or a chain row set to Inside, as for #9163.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9163
//! pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether #9213 can change the path of this operation.
fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, .. } = params else {
        return false;
    };
    let helix = *entry == Entry3D::Helix || links.arm(*entry) == Entry3D::Helix;
    helix && (*side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside)))
}

/// Write the #9213 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-helix-off-lattice-start-9213");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9213): digest as a document saved before the salt did.
    static SKIP_9213: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9213.with(std::cell::Cell::get)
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
    use crate::operation::{ChainOverride, OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>, inside_row: bool) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { side, entry, links, chain_overrides, .. } = &mut p {
            (*side, *entry, links.transition) = (s, e, transition);
            if inside_row {
                let chain = crate::geometry::sketch_chains::ChainId(1);
                chain_overrides.push(ChainOverride { entity: "sketch".into(), chain, side: Some(ChainSide::Inside), reverse: false });
            }
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn a_bore_side_contour_that_flies_a_helix_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9213.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9213.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let helix = Some(Entry3D::Helix);
        for t in [None, helix, Some(Entry3D::Ramp)] {
            assert!(stale(&contour(Side::Inside, Entry3D::Helix, t, false)), "{t:?}: Inside");
            assert!(stale(&contour(Side::Auto, Entry3D::Helix, t, false)), "{t:?}: Auto can resolve to Inside");
            assert!(stale(&contour(Side::Outside, Entry3D::Helix, t, true)), "{t:?}: a chain row set to Inside");
            assert!(!stale(&contour(Side::Outside, Entry3D::Helix, t, false)), "{t:?}: the wall side flies no helix");
        }
        for e in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Arc] {
            assert!(stale(&contour(Side::Inside, e, helix, false)), "{e:?}: a Helix transition");
            assert!(!stale(&contour(Side::Inside, e, None, false)), "{e:?}: no helix");
        }
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}
