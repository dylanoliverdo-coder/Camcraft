//! The scoped salt of #9163: a helix of a 2D Contour could meet the steep
//! floor of the helix one level up and cut more than one stepdown (4.40 mm
//! with a 4 mm stepdown) under `OpStatus::Ok`. A cache made before reads
//! Stale once.
//!
//! Scope, read from the motion code: `contour_bore_helix::helix_onto` changes
//! a turn only over the floor of an earlier helix on the same orbit, so the
//! later levels go down by a helix. The entry does not matter: after another
//! entry #8835 holds only the first helix to one stepdown in each turn, and
//! the helix of the fourth level can meet a steep floor of the third. The bore
//! side is a side that is not Outside or a chain row set to Inside, as for
//! #8835.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8835
//! pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether #9163 can change the path of this operation.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, .. } = params else {
        return false;
    };
    let later_helix = links.arm(*entry) == Entry3D::Helix;
    let bore = *side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside));
    later_helix && bore
}

/// Write the #9163 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-second-helix-floor-9163");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9163): digest as a document saved before the salt did.
    static SKIP_9163: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9163.with(std::cell::Cell::get)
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
    fn only_a_bore_side_contour_with_a_helix_onto_its_later_levels_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9163.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9163.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let (helix, ramp) = (Some(Entry3D::Helix), Some(Entry3D::Ramp));
        for t in [None, helix] {
            assert!(stale(&contour(Side::Inside, Entry3D::Helix, t, false)), "{t:?}: Inside");
            assert!(stale(&contour(Side::Auto, Entry3D::Helix, t, false)), "{t:?}: Auto can resolve to Inside");
            assert!(stale(&contour(Side::Outside, Entry3D::Helix, t, true)), "{t:?}: a chain row set to Inside");
            assert!(!stale(&contour(Side::Outside, Entry3D::Helix, t, false)), "{t:?}: the wall side flies no helix");
        }
        assert!(!stale(&contour(Side::Inside, Entry3D::Helix, ramp, false)), "a Ramp transition: one helix only");
        for e in [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Arc] {
            assert!(stale(&contour(Side::Inside, e, helix, false)), "{e:?}: the helix of the fourth level can change");
            assert!(!stale(&contour(Side::Outside, e, helix, false)), "{e:?}: the wall side flies no helix");
            assert!(!stale(&contour(Side::Inside, e, None, false)), "{e:?}: no helix");
        }
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}
