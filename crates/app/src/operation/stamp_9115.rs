//! The scoped salt of #9115: a 2D Contour with an Arc descent could plunge a
//! tool that is not centre-cutting into stock that stands over Top Z by no
//! more than the plunge height; that job is refused by name now. A cache made
//! before reads Stale once. A centre-cutting tool, and a contour with no Arc
//! descent, keep their stamp. The stock is not in the parameters, so each such
//! contour takes the salt.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8540
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::machining3d::Entry3D;
use crate::model;

/// Whether `params` is a 2D Contour that goes down on an arc, at its entry or
/// between two levels. The generator asks the same for its check of a new
/// plan, so a path that the check can change always takes the salt.
pub(in crate::operation) fn arc_descent(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { entry, links, .. } if *entry == Entry3D::Arc || links.arm(*entry) == Entry3D::Arc)
}

/// Write the #9115 salt into `h` where an older build could post the plunge.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let may_not_plunge = || model::find_by_name(world, tool_name).and_then(|e| model::tool_of(world, &e)).is_some_and(|t| !t.center_cutting);
    if arc_descent(params) && may_not_plunge() {
        h.write(b"contour-arc-drop-carried-stock-9115");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History};
    use crate::operation::{OpType, seed_params};
    use crate::tools::{Tool, catalog};

    fn salted(center_cutting: bool, p: &OpParams) -> bool {
        let world = crate::world::new_world();
        let em = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
        History::default().execute(&world, AddTool::new(&world, "T", Tool { center_cutting, ..em }).expect("tool"));
        let mut h = std::hash::DefaultHasher::new();
        write(&world, "T", p, &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    fn contour(enter: Entry3D, step: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { entry, links, .. } = &mut p {
            (*entry, links.transition) = (enter, step);
        }
        p
    }

    #[test]
    fn only_an_arc_contour_of_a_tool_that_may_not_plunge_takes_the_9115_salt() {
        for p in [contour(Entry3D::Arc, None), contour(Entry3D::Arc, Some(Entry3D::Ramp)), contour(Entry3D::Plunge, Some(Entry3D::Arc))] {
            assert!(salted(false, &p), "an old path with the plunge reads stale");
            assert!(!salted(true, &p), "a centre-cutting tool keeps its stamp");
        }
        for arm in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
            assert!(!salted(false, &contour(arm, None)), "{arm:?}: no arc keeps its stamp");
        }
        assert!(!salted(false, &seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_9115_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9115::write(world, tool_name, params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
