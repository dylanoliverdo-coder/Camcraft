//! The scoped salt of #8835: a Helix transition of a 2D Contour under a
//! different first entry drops at most one stepdown in each turn, and beside
//! a "Do not touch" item its new orbit is cut one stepdown at a time. A
//! cache made before can hold a helix that cuts 8 mm with a 4 mm stepdown
//! under `OpStatus::Ok`, so it reads Stale once.
//!
//! Scope, read from the motion code: the turn is held only in the Helix arm
//! of `contour_bore::bore_entry` in a column that no level opened. After a
//! Helix entry the first level opened it (`contour_step::column_opened`), so
//! such an operation keeps its stamp. The bore side is a side that is not
//! Outside or a chain row set to Inside, as for #8398.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8398
//! pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether #8835 can change the path of this operation.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, .. } = params else {
        return false;
    };
    let new_column = *entry != Entry3D::Helix && links.arm(*entry) == Entry3D::Helix;
    let bore = *side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside));
    new_column && bore
}

/// Write the #8835 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-helix-transition-stepdown-8835");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8835): digest as a document saved before the salt did.
    static SKIP_8835: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_8835.with(std::cell::Cell::get)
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
    fn only_a_bore_side_helix_transition_into_a_new_column_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_8835.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_8835.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let (helix, ramp) = (Some(Entry3D::Helix), Some(Entry3D::Ramp));
        for e in [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Arc] {
            assert!(stale(&contour(Side::Inside, e, helix, false)), "{e:?}: Inside");
            assert!(stale(&contour(Side::Auto, e, helix, false)), "{e:?}: Auto can resolve to Inside");
            assert!(stale(&contour(Side::Outside, e, helix, true)), "{e:?}: a chain row set to Inside");
            assert!(!stale(&contour(Side::Outside, e, helix, false)), "{e:?}: the wall side flies no helix");
            assert!(!stale(&contour(Side::Inside, e, None, false)), "{e:?}: no helix");
            assert!(!stale(&contour(Side::Inside, e, ramp, false)), "{e:?}: a Ramp transition");
        }
        for t in [None, helix, ramp] {
            assert!(!stale(&contour(Side::Inside, Entry3D::Helix, t, false)), "{t:?}: the Helix entry opened the column");
        }
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}
