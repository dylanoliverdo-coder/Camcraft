//! The scoped salt of #7370: with a Ramp or a Helix entry, the level read of
//! the 2D Contour, 2D Offset, 2D Adaptive and Circular arms can look over the
//! sweep of the plan, not over its box (`top_stock::reads_along`). Where
//! stock stood only at a corner of the box, the level at Top goes. The read
//! runs only when an operation that cuts (or a carry) is ahead, so only
//! those caches read Stale once. Every other op keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::machining3d::Entry3D;

/// Whether this op can read its levels along the plan: a Ramp or a Helix
/// entry of such a kind. It holds each setting of `top_stock::reads_along`.
pub(in crate::operation) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { entry, .. } | OpParams::Offset2D { entry, .. } | OpParams::Adaptive2D { entry, .. } | OpParams::Circular { entry, .. }
        if matches!(entry, Entry3D::Ramp | Entry3D::Helix))
}

/// Write the #7370 salt into `h` where [`applies`] holds and an operation
/// that cuts, or a carry, is ahead of `name` (`rest::prior_digest`).
pub(in crate::operation) fn write(world: &World, name: &str, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && crate::rest::prior_digest(world, name, setup).is_some() {
        h.write(b"level-read-over-the-sweep-7370");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn the_salt_moves_the_digest_of_the_arms_that_read_over_the_plan_only() {
        for kind in [OpType::Contour, OpType::Offset2D, OpType::Adaptive2D, OpType::Circular] {
            for (chosen, stale) in [(Entry3D::Ramp, true), (Entry3D::Helix, true), (Entry3D::Plunge, false), (Entry3D::Arc, false)] {
                assert_eq!(applies(&with_entry(kind, chosen)), stale, "{kind:?} {chosen:?}");
            }
        }
        for kind in [OpType::Pocket, OpType::Face] {
            assert!(!applies(&seed_params(kind.ordinal())), "{kind:?} keeps its stamp");
        }
    }

    fn with_entry(kind: OpType, chosen: Entry3D) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Contour { entry, .. } | OpParams::Offset2D { entry, .. } | OpParams::Adaptive2D { entry, .. } | OpParams::Circular { entry, .. } = &mut p {
            *entry = chosen;
        }
        p
    }

    /// The salt is written only for a Contour with a cut ahead of it.
    #[test]
    fn the_salt_needs_a_cut_ahead() {
        use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
        use crate::geometry::{Point3, cube};
        use crate::operation::{Height, SrcRef};
        let world = crate::world::new_world();
        let mut history = History::default();
        history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 36.0))));
        let stock = crate::stock::StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
        history.execute(&world, SetStock::new(&world, stock, crate::schema::Location::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("tool");
        history.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
        let face = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
            stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        let contour = with_entry(OpType::Contour, Entry3D::Ramp);
        for (name, params) in [("F", face), ("C", contour.clone())] {
            history.execute(&world, CreateOperation::new(&world, name, "T", SrcRef::Entity("part".into()), params).expect("create"));
        }
        let digest = |name: &str| {
            let mut h = std::hash::DefaultHasher::new();
            write(&world, name, None, &contour, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_eq!(digest("C"), empty, "nothing ahead is cut yet: no salt");
        history.execute(&world, GenerateOperation::new(&world, "F").expect("generate"));
        assert_ne!(digest("C"), empty, "the Face ahead cuts: the salt is written");
        assert_eq!(digest(""), empty, "no name, no predecessors: no salt");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7370::write(world, op_name, setup, params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
