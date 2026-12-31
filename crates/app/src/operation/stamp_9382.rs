//! The scoped salt of #9382: a Ramp level transition of the 3D ladder took the
//! tool by rapid down to the floor of the level above, with no plunge height.
//! A cache made before reads Stale once. It is written for the three kinds
//! that run that ladder (3D Pocket, Multi-Axis Rough, Rotary Offset) where the
//! user set a Ramp transition: each other transition had the margin already.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining3d::Entry3D;

/// Whether #9382 can change this operation's path.
pub(super) fn applies(params: &OpParams) -> bool {
    super::stamp_7498::applies(params) && params.links().is_some_and(|l| l.transition == Some(Entry3D::Ramp))
}

/// Write the #9382 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"ladder-ramp-transition-plunge-height-9382");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9382): digest as a document saved before the salt did.
    static SKIP_9382: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9382.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;


    const TOOL: &str = "EM-1000-4FL";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn with(kind: OpType, transition: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        p.links_mut().expect("a level ladder").transition = transition;
        p
    }

    /// The digest that a cache from before #9382 holds.
    fn before<T>(f: impl FnOnce() -> T) -> T {
        SKIP_9382.set(true);
        let r = f();
        SKIP_9382.set(false);
        r
    }

    #[test]
    fn only_a_ramp_transition_of_the_3d_ladder_reads_stale() {
        let (world, _) = world();
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = || current_stamp(&world, TOOL, &part, p, "Op", None).expect("digest").0;
            before(digest) != digest()
        };
        for kind in [OpType::Pocket3D, OpType::MultiAxisRough, OpType::RotaryOffset] {
            assert!(stale(&with(kind, Some(Entry3D::Ramp))), "{kind:?}: its ramp started on the floor above");
            for other in [None, Some(Entry3D::Plunge), Some(Entry3D::Helix), Some(Entry3D::Arc)] {
                assert!(!stale(&with(kind, other)), "{kind:?}, {other:?}: had the margin, keeps its stamp");
            }
        }
        assert!(!stale(&with(OpType::Pocket, Some(Entry3D::Ramp))), "the 2D ladder keeps its stamp");
    }

    #[test]
    fn a_path_saved_before_9382_reads_stale_and_then_regenerates() {
        let (world, mut h) = world();
        let params = with(OpType::Pocket3D, Some(Entry3D::Ramp));
        before(|| {
            h.execute(&world, CreateOperation::new(&world, "P1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
            h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
        });
        let e = crate::model::find_by_name(&world, "P1").expect("op entity");
        assert_eq!(status_of(&world, &e), OpStatus::Stale, "the older path is not current");
        assert!(crate::posting::post_setup_unwritten(&world).is_err(), "a stale path must refuse to post");
        h.execute(&world, GenerateOperation::new(&world, "P1").expect("regenerate"));
        assert_eq!(status_of(&world, &e), OpStatus::Ok);
    }
}
