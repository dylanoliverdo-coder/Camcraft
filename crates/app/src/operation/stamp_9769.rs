//! The scoped salt of #9769. Law (d7) now models earlier leaning cuts by
//! their swept tilted flute volume rather than an infinite vertical column, so
//! standing metal over a leaning cut stays standing for rapid holder checks. A
//! saved cache from before this fix can carry a clean verdict over a hidden
//! holder collision and reads Stale once (`#3704`).
//!
//! Provenance: our own staleness design (`stamp`, `#3704`, the `#9056` scope);
//! no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the salt into `h` where law (d7) reads leaning paths.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && super::stamp_9056::applies(params) {
        h.write(b"leaning-cut-rapid-stock-9769");
    }
}

#[cfg(test)]
thread_local! {
    static SKIP_LEAN_CUT_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_LEAN_CUT_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, History, SetStock};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn a_leaning_op_cache_reads_stale_under_the_9769_law() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let tool = |id: &str| {
            crate::tools::catalog().into_iter().find(|(n, _)| *n == id).map(|(_, t)| t).expect("catalog tool")
        };
        h.execute(&world, AddTool::new(&world, "BN-0600", tool("BN-0600")).expect("ball"));
        h.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool("EM-0600-4FL")).expect("flat"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock"));
        let mut salted = |name: &str, tool_name: &str, params: &OpParams| {
            h.execute(&world, CreateOperation::new(&world, name, tool_name, SrcRef::Stock, params.clone()).expect("op"));
            let stamp = |skip: bool| {
                SKIP_LEAN_CUT_SALT.with(|c| c.set(skip));
                let s = current_stamp(&world, tool_name, &SrcRef::Stock, params, name, None).expect("digest");
                SKIP_LEAN_CUT_SALT.with(|c| c.set(false));
                s
            };
            stamp(false) != stamp(true)
        };
        assert!(salted("Op1", "BN-0600", &seed_params(OpType::MultiAxisContour.ordinal())));
        assert!(!salted("Op2", "EM-0600-4FL", &seed_params(OpType::Pocket.ordinal())));
        let mut finish = seed_params(OpType::Finish3D.ordinal());
        assert!(!salted("Op3", "BN-0600", &finish));
        let OpParams::Finish3D { holder_tilt, .. } = &mut finish else { panic!("Finish3D") };
        *holder_tilt = Some(70.0);
        assert!(salted("Op4", "BN-0600", &finish));
    }
}
