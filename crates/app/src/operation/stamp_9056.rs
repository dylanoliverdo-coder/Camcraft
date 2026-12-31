//! The scoped salt of #9056. The shank and the holder on a leaning rapid are
//! now read against the standing stock, whatever the height of the tip. A cache
//! made before can hold such a rapid with a clean verdict, so it reads Stale
//! once and cannot post. How far a holder comes under the tip depends on the
//! poses of the path, which the parameters do not state. So each operation that
//! can lean its tool is salted: the multi-axis kinds, and a 3D Finish with a
//! holder tilt. The rotary kinds and the cross drill, whose rapids the law does
//! not read, and each operation that keeps its tool upright keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::verify::Mode;

/// Whether this op can lean its tool in its own frame: each multi-axis kind, and
/// a 3D Finish whose holder tilt is on (`multiaxis::upright_tilt`).
fn leans(params: &OpParams) -> bool {
    super::first_traverse_posed::multi_axis(params) || matches!(params, OpParams::Finish3D { holder_tilt: Some(_), .. })
}

/// Whether this op can hold a rapid that #9056 judges.
pub(super) fn applies(params: &OpParams) -> bool {
    leans(params) && !matches!(params.kind().info().mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve)
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(params) {
        h.write(b"leaning-rapid-stack-9056");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_LEANING_STACK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_LEANING_STACK_SALT.with(std::cell::Cell::get)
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
        let salted_with = |params: &OpParams| {
            let stamp = |before: bool| {
                SKIP_LEANING_STACK_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, "BN6", &SrcRef::Stock, params, "Op", None).expect("digest");
                SKIP_LEANING_STACK_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let salted = |kind: OpType| salted_with(&seed_params(kind.ordinal()));
        for kind in [OpType::MultiAxisContour, OpType::Contour5D, OpType::Parallel5D, OpType::Swarf, OpType::Flow5D] {
            assert!(salted(kind), "{kind:?} leans: stale");
        }
        for kind in [OpType::RotaryContour, OpType::Finish3D, OpType::Pocket, OpType::Drill] {
            assert!(!salted(kind), "{kind:?}: kept");
        }
        // A 3D Finish leans only with its holder tilt.
        let finish = |tilt: Option<f64>| {
            let mut p = seed_params(OpType::Finish3D.ordinal());
            let OpParams::Finish3D { holder_tilt, .. } = &mut p else { panic!("the 3D Finish seed") };
            *holder_tilt = tilt;
            p
        };
        assert!(salted_with(&finish(Some(70.0))), "3D Finish with a holder tilt leans: stale");
        assert!(!salted_with(&finish(None)), "3D Finish without one: kept");
    }
}
