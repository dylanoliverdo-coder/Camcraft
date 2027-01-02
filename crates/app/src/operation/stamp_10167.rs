//! The scoped salt of #10167: a wall or an underside over the entry of a thread,
//! and a slow cone at an end of it, are no part of its bore. A cache made before
//! can hold a path that cuts such a face, judged clean, so it reads Stale once.
//!
//! Scope: each internal Thread, blind or through - only these carry the grant of
//! the thread wall (`thread_op::bores`). No other operation.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #10167 salt into `h` for an internal Thread.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Thread { external: false, .. }) && !skip_salt() {
        h.write(b"thread-bore-proved-circle-10167");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#10167): digest as a project saved before the salt did.
    static SKIP_10167: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_10167.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::ThreadHand;
    use crate::commands::{AddTool, History, SetStock};
    use crate::drilling::Hole;
    use crate::geo2d::Point2;
    use crate::operation::{Height, SrcRef, current_stamp};
    use crate::stock::StockShape;
    use crate::thread_mill::thread_mill;

    fn hole(through: bool) -> Hole {
        Hole { xy: Point2::new(20.0, 20.0), radius: 1.25, entry_z: 20.0, floor_z: 8.0, through, stepped: false }
    }

    fn thread(through: bool, external: bool) -> OpParams {
        OpParams::Thread {
            clearance_z: Height::fixed(30.0),
            retract_z: None,
            top_z: Height::fixed(20.0),
            bottom_z: None,
            infeed: 0.1,
            feed: 300.0,
            plunge_feed: 120.0,
            climb: true,
            holes: vec![hole(through)],
            pitch: Some(0.5),
            hand: ThreadHand::Right,
            external,
            passes: Default::default(),
            break_through: None,
            insert: None,
            picks: Default::default(),
        }
    }

    #[test]
    fn each_internal_thread_and_no_other_operation_takes_the_10167_salt() {
        let (world, mut h) = (crate::world::new_world(), History::default());
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("stock"));
        h.execute(&world, AddTool::new(&world, "TM", thread_mill(1.8, 0.75, 0.4, 0.5)).expect("the mill"));
        let drill = OpParams::Drill {
            break_through: None,
            break_through_from: Default::default(),
            clearance_z: Height::fixed(30.0),
            retract_z: None,
            top_z: Height::fixed(22.0),
            bottom_z: None,
            cycle: Default::default(),
            peck: 0.0,
            dwell: 0.0,
            feed: 130.0,
            plunge_feed: 100.0,
            holes: vec![hole(true)],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        let rows = [("through", thread(true, false), true), ("blind", thread(false, false), true), ("external", thread(false, true), false), ("drill", drill, false)];
        for (name, params, salted) in rows {
            let stamp = || current_stamp(&world, "TM", &SrcRef::Stock, &params, "X", None).expect("a stamp");
            let now = stamp();
            SKIP_10167.set(true);
            let old = stamp();
            SKIP_10167.set(false);
            assert_eq!(old != now, salted, "{name}");
        }
    }
}
