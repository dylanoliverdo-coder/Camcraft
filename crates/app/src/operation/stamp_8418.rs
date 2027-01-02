//! The scoped salt of #8418. `shaped_rest::judge` now skips a closed solid's
//! flat bottom face at its lower bound for upright flat or bull-nose
//! `Finish3D` Waterline passes with a stated stepdown. A cache made before
//! this change keeps its old "rest unmeasured" hold and reads Stale once
//! (`#3704`). Every other tool shape, leaning pass, stepdown-less pass, and
//! operation kind keeps its stamp.
//!
//! Provenance: our own staleness design (`stamp`, `#3704`); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Whether this op reaches `shaped_rest::judge` (`verify/finish.rs:112-124`).
fn applies(world: &World, tool_name: &str, params: &OpParams) -> bool {
    let OpParams::Finish3D { stepdown: Some(_), holder_tilt: None, .. } = params else {
        return false;
    };
    model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| {
            let c = crate::verify::Cutter::of(&t);
            c.corner_r >= 0.0 && c.corner_r < c.radius && c.tip_angle == 0.0 && c.undercut.is_none()
        })
}

/// Write the #8418 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, params) {
        h.write(b"waterline-shaped-rest-bottom-8418");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_WATERLINE_BOTTOM_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_WATERLINE_BOTTOM_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, History, SetStock};
    use crate::finishing3d::FinishPattern;
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn waterline_flat_and_bull_cache_reads_stale_under_the_8418_law() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let tool = |id: &str| {
            crate::tools::catalog().into_iter().find(|(n, _)| *n == id).map(|(_, t)| t).expect("catalog tool")
        };
        h.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool("EM-0600-4FL")).expect("flat"));
        h.execute(&world, AddTool::new(&world, "BB-0600-R1", tool("BB-0600-R1")).expect("bull"));
        h.execute(&world, AddTool::new(&world, "BN-0600", tool("BN-0600")).expect("ball"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock"));
        let mut salted = |name: &str, tool_name: &str, params: &OpParams| {
            h.execute(&world, CreateOperation::new(&world, name, tool_name, SrcRef::Stock, params.clone()).expect("op"));
            let stamp = |skip: bool| {
                SKIP_WATERLINE_BOTTOM_SALT.with(|c| c.set(skip));
                let s = current_stamp(&world, tool_name, &SrcRef::Stock, params, name, None).expect("digest");
                SKIP_WATERLINE_BOTTOM_SALT.with(|c| c.set(false));
                s
            };
            stamp(false) != stamp(true)
        };
        let wl = |sd: Option<f64>, tilt: Option<f64>| {
            let mut p = seed_params(OpType::Finish3D.ordinal());
            let OpParams::Finish3D { pattern, stepdown, holder_tilt, .. } = &mut p else { panic!("Finish3D") };
            *pattern = FinishPattern::Waterline;
            *stepdown = sd;
            *holder_tilt = tilt;
            p
        };
        assert!(salted("OpFlat", "EM-0600-4FL", &wl(Some(0.5), None)), "flat waterline");
        assert!(salted("OpBull", "BB-0600-R1", &wl(Some(0.5), None)), "bull waterline");
        assert!(!salted("OpBall", "BN-0600", &wl(Some(0.5), None)), "ball nose never reaches shaped_rest");
        assert!(!salted("OpNoStep", "EM-0600-4FL", &wl(None, None)), "no stepdown");
        assert!(!salted("OpTilt", "EM-0600-4FL", &wl(Some(0.5), Some(70.0))), "leaning pass");
        assert!(!salted("OpPocket", "EM-0600-4FL", &seed_params(OpType::Pocket.ordinal())), "other op kind");
    }
}
