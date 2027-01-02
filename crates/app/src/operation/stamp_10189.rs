//! The scoped salt of #10189. A tap is now judged at its full diameter in a
//! smaller hole on the axis of the hole that it threads. A cache made before
//! can hold such a cut with a clean verdict, so it reads Stale once and cannot
//! post. The scope is each operation that the new step can judge: a tap in a
//! tapping cycle with a core reading (`tap_core::core_tool`). A drill, and a
//! tap in another cycle, keep their stamps.
//!
//! Provenance: our own staleness design (`stamp`, `#3704`, the `#8407`
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;
use crate::tools::ToolKind;

/// Write the salt into `h` where `tap_core::keep_past_own_wall` can judge.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let judged = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| t.kind == ToolKind::Tap && super::tap_core::core_tool(&t, params, None).is_some());
    if judged && !skip_salt() {
        h.write(b"tap-past-own-wall-10189");
    }
}

#[cfg(test)]
thread_local! {
    static SKIP_TAP_WALL_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_TAP_WALL_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, History, SetStock};
    use crate::drilling::CycleChoice;
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn a_tap_saved_before_the_own_wall_law_reads_stale_and_a_drill_does_not() {
        let world = crate::world::new_world();
        let mut h = History::default();
        for id in ["TAP-M8", "DR-0680"] {
            let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == id).map(|(_, t)| t).expect("catalog tool");
            h.execute(&world, AddTool::new(&world, id, tool).expect("tool"));
        }
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock"));
        let mut salted = |name: &str, tool_name: &str, how: CycleChoice| {
            let mut params = seed_params(OpType::Drill.ordinal());
            let OpParams::Drill { cycle, .. } = &mut params else { panic!("Drill") };
            *cycle = how;
            h.execute(&world, CreateOperation::new(&world, name, tool_name, SrcRef::Stock, params.clone()).expect("op"));
            let stamp = |skip: bool| {
                SKIP_TAP_WALL_SALT.with(|c| c.set(skip));
                let s = current_stamp(&world, tool_name, &SrcRef::Stock, &params, name, None).expect("digest");
                SKIP_TAP_WALL_SALT.with(|c| c.set(false));
                s
            };
            stamp(false) != stamp(true)
        };
        assert!(salted("Op1", "TAP-M8", CycleChoice::Tap));
        assert!(salted("Op2", "TAP-M8", CycleChoice::FloatingTap));
        assert!(salted("Op3", "TAP-M8", CycleChoice::ChipBreakTap));
        assert!(salted("Op4", "TAP-M8", CycleChoice::Auto));
        assert!(!salted("Op5", "DR-0680", CycleChoice::Drill));
        assert!(!salted("Op6", "DR-0680", CycleChoice::Auto));
    }
}
