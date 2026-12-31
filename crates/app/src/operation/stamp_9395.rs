//! The scoped salt of #9395. The flutes of a leaning rapid are now read against
//! the standing stock, whatever the place of the tip. A cache made before can
//! hold such a rapid with a clean verdict, so it reads Stale once and cannot
//! post. The kinds are those of #9056, for the same reason: the poses are in the
//! path, and the parameters do not state them.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the salt into `h` for a kind that leans its tool.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && super::stamp_9056::applies(params) {
        h.write(b"leaning-rapid-flutes-9395");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_LEANING_FLUTES_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_LEANING_FLUTES_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn only_a_kind_that_leans_its_tool_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let ball = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN6", ball).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        let salted = |kind: OpType| {
            let stamp = |before: bool| {
                SKIP_LEANING_FLUTES_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, "BN6", &SrcRef::Stock, &seed_params(kind.ordinal()), "Op", None).expect("digest");
                SKIP_LEANING_FLUTES_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        for kind in [OpType::MultiAxisContour, OpType::Contour5D, OpType::Parallel5D, OpType::Swarf, OpType::Flow5D] {
            assert!(salted(kind), "{kind:?} leans: stale");
        }
        for kind in [OpType::RotaryContour, OpType::Finish3D, OpType::Pocket, OpType::Drill] {
            assert!(!salted(kind), "{kind:?}: kept");
        }
    }
}
