//! The scoped salt of #9852. The rotary law now reads a declared round stock at
//! its true radius, and a ball cuts with the part of it that is in the flute
//! only. A cache made before can hold a shank that rubs in the stock with a clean
//! verdict, so it reads Stale once and cannot post. The salt is for the rotary
//! kinds, on a declared cylinder or with a ball whose flute is shorter than its
//! diameter. A rotary operation on a box or on a stock from a model, with a
//! longer flute or a tool that is no ball, keeps its stamp, as each other kind.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9335
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::stock::StockShape;
use crate::tools::ToolKind;

/// Whether the ball of this tool goes on over the end of its flute. A flute
/// that is no number proves nothing: salted.
fn short_ball(world: &World, tool_name: &str) -> bool {
    crate::model::find_by_name(world, tool_name)
        .and_then(|e| crate::model::tool_of(world, &e))
        .is_some_and(|t| t.kind == ToolKind::BallNose && (t.flute_len.is_nan() || t.flute_len < t.diameter))
}

/// Whether this op can hold a move that #9852 judges in a different way.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, params: &OpParams) -> bool {
    if super::rotary_law::rotary_tolerance(params).is_none() {
        return false;
    }
    let shape = crate::setup_stock::effective_stock_entity(world, setup).and_then(|e| crate::model::stock_def_of(world, &e));
    matches!(shape, Some(StockShape::Cylinder { .. })) || short_ball(world, tool_name)
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, setup, params) {
        h.write(b"rotary-true-round-and-flute-end-9852");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_ROTARY_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ROTARY_SALT.with(std::cell::Cell::get)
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

    const ROTARY: [OpType; 5] = [OpType::RotaryContour, OpType::RotaryParallel, OpType::RotaryOffset, OpType::RotaryFlow, OpType::RotaryGuided];

    /// Whether the salt moves the stamp of a `kind` on `shape`, with the 6 mm
    /// catalog tool `tool` and a flute of `flute` mm.
    fn salted(kind: OpType, shape: StockShape, tool: &str, flute: f64) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mut t = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
        t.flute_len = flute;
        h.execute(&world, AddTool::new(&world, "T", t).expect("tool"));
        h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        let stamp = |before: bool| {
            SKIP_ROTARY_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "T", &SrcRef::Stock, &seed_params(kind.ordinal()), "Op", None).expect("digest");
            SKIP_ROTARY_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_rotary_cache_on_a_round_or_with_a_short_ball_reads_stale_once() {
        let round = || StockShape::Cylinder { diameter: 20.0, height: 30.0 };
        let block = || StockShape::Box { dx: 20.0, dy: 20.0, dz: 30.0 };
        for kind in ROTARY {
            assert!(salted(kind, round(), "BN-0600", 15.0), "{kind:?}: a round");
            assert!(salted(kind, block(), "BN-0600", 5.9), "{kind:?}: a ball with a short flute");
            assert!(!salted(kind, block(), "BN-0600", 6.0), "{kind:?}: the whole ball is in the flute");
            assert!(!salted(kind, block(), "EM-0600-4FL", 5.9), "{kind:?}: no ball");
        }
        for kind in [OpType::Pocket, OpType::Finish3D, OpType::Contour5D] {
            assert!(!salted(kind, round(), "BN-0600", 5.9), "{kind:?}: the rotary law does not read it");
        }
    }
}
