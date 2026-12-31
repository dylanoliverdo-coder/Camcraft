//! The scoped salt of #9318. The rapid law now finds a core that is thinner than
//! the step of its march. A cache made before can hold such a rapid with a clean
//! verdict, and the post reads the verdict of the cache. So it reads Stale once
//! and cannot post before a regenerate. The height is that of
//! [`super::stamp_9001`]: the lower plane of an upright Drill's rapids, and the
//! bottom of each other kind. Clearance and Retract are no lower limit there: a
//! hop past a tab, a start of a helix and a 3D link travel sideways under them.
//! An op whose height is at or over the top of the stock never had such a rapid
//! in question, and it keeps its stamp. So do the modes that the law does not
//! read, and the kinds with a law of their own ([`own_law`]). An op whose
//! heights or stock can not be read is salted.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9001
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::verify::Mode;

/// The kinds that `generate` judges by a law of their own. They return before
/// the milling verifier, so #9318 can not change their verdict.
fn own_law(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Probe { .. }
            | OpParams::PlasmaProfile(_)
            | OpParams::WaterjetProfile(_)
            | OpParams::LaserProfile(_)
            | OpParams::CenterPunch(_)
            | OpParams::WireContour(_)
            | OpParams::SinkerBurn(_)
            | OpParams::SinkerSideBurn(_)
    )
}

/// Whether this op can hold a rapid that #9318 judges anew.
fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve) || own_law(params) {
        return false;
    }
    let excess = super::material::judged_excess(world, setup, src).max(0.0);
    !super::stamp_9001::lowest_and_top(world, setup, src, params).is_some_and(|(low, top)| low - excess >= top)
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"rapid-thin-core-9318");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_THIN_CORE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_THIN_CORE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
    use crate::operation::{Height, OpStatus, OpType, current_stamp, seed_params, status_of};
    use crate::schema::Location;
    use crate::stock::StockShape;

    const MILL: &str = "EM-0600-4FL";

    fn world(h: &mut History) -> World {
        let world = crate::world::new_world();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, MILL, mill).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 56.0, dz: 13.0 }, Location::default()).expect("stock"));
        world
    }

    fn as_before<T>(f: impl FnOnce() -> T) -> T {
        SKIP_THIN_CORE_SALT.with(|c| c.set(true));
        let out = f();
        SKIP_THIN_CORE_SALT.with(|c| c.set(false));
        out
    }

    fn salted(world: &World, p: &OpParams) -> bool {
        let stamp = || current_stamp(world, MILL, &SrcRef::Stock, p, "Op", None).expect("digest");
        as_before(stamp) != stamp()
    }

    fn drill(hop: f64) -> OpParams {
        let mut p = seed_params(OpType::Drill.ordinal());
        if let OpParams::Drill { clearance_z, retract_z, top_z, .. } = &mut p {
            (*clearance_z, *retract_z, *top_z) = (Height::fixed(50.0), Some(Height::fixed(hop)), Height::fixed(5.0));
        }
        p
    }

    fn circular() -> OpParams {
        let mut p = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { radius, clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut p {
            (*radius, *stepdown) = (7.0, 2.0);
            (*clearance_z, *retract_z) = (Height::fixed(22.0), Some(Height::fixed(15.0)));
            (*top_z, *bottom_z) = (Height::fixed(13.0), Height::fixed(9.0));
        }
        p
    }

    #[test]
    fn only_an_op_that_can_go_under_the_stock_top_reads_stale() {
        let w = world(&mut History::default());
        assert!(salted(&w, &circular()), "a pocket in the stock: stale");
        assert!(salted(&w, &drill(12.0)), "a hop in the stock: stale");
        assert!(!salted(&w, &drill(13.0)), "a hop at the top: kept");
    }

    #[test]
    fn a_kind_with_a_law_of_its_own_keeps_its_stamp() {
        let w = world(&mut History::default());
        for kind in [
            OpType::Probe,
            OpType::PlasmaProfile,
            OpType::WaterjetProfile,
            OpType::LaserProfile,
            OpType::CenterPunch,
            OpType::WireContour,
            OpType::SinkerBurn,
            OpType::SinkerSideBurn,
        ] {
            assert!(!applies(&w, None, &SrcRef::Stock, &seed_params(kind.ordinal())), "{kind:?}");
        }
    }

    /// A project saved before the change posts nothing until it is generated
    /// again.
    #[test]
    fn an_old_cache_is_refused_by_the_post_until_a_regenerate() {
        let mut h = History::default();
        let w = world(&mut h);
        h.execute(&w, CreateOperation::new(&w, "C1", MILL, SrcRef::Stock, circular()).expect("create"));
        as_before(|| h.execute(&w, GenerateOperation::new(&w, "C1").expect("generate")));
        let op = crate::model::find_by_name(&w, "C1").expect("op");
        assert_eq!(status_of(&w, &op), OpStatus::Stale);
        assert!(crate::posting::post_setup_unwritten(&w).is_err(), "a stale path does not post");
        h.execute(&w, GenerateOperation::new(&w, "C1").expect("generate again"));
        assert_eq!(status_of(&w, &op), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&w).expect("the new path posts");
    }
}
