//! The scoped salt of #9716. Law (c4) read a column that the edge of the cutter had passed as cleared whole. A path of short moves
//! could thus take a neck through stock over the flutes with no finding. A cache made before can hold such a path with a clean
//! verdict, so it reads Stale once and cannot post. Only an op whose shank or holder is no wider than the cutter ([`in_the_kerf`])
//! and can go under the top of its stock is salted. A neck that is drawn on the tool counts as the law reads it, also under a wide
//! stated shank. The kinds, the heights and the unknown cases are those of [`super::stamp_9000`].
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9000 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Whether a band of this radius is read on what the flutes left: no wider than the cutter (law (c4)), or wider by no more than
/// the tolerance on each side of the comparison (the bands of law (c5) with no annulus to read).
fn in_the_kerf(band: f64, cutter: f64) -> bool {
    band <= cutter + 2.0 * crate::operation::material::GOUGE_TOL + 1e-9
}

/// Write the salt into `h` where a band [`in_the_kerf`] can enter the stock over the flutes.
pub(in crate::operation) fn write(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && super::stamp_9000::enters(world, tool_name, setup, src, params, in_the_kerf) {
        h.write(b"neck-over-the-flutes-9716");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_NECK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_NECK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, seed_params};
    use crate::stock::StockShape;

    fn salted(world: &World, tool: &str, p: &OpParams) -> bool {
        let mut h = std::hash::DefaultHasher::new();
        write(world, tool, None, &SrcRef::Stock, p, &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    /// A block 30 high. The neck starts 8 over the tip.
    #[test]
    fn only_an_op_whose_neck_can_enter_the_stock_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("end mill");
        let necked = crate::tools::Tool { flute_len: 8.0, shank_d: 4.0, shank_len: 20.0, holder_d: 20.0, holder_len: 25.0, ..mill };
        let wide = crate::tools::Tool { shank_d: 10.0, ..necked.clone() };
        let hair = crate::tools::Tool { shank_d: 6.04, ..necked.clone() };
        for (name, tool) in [("Necked", necked), ("Wide", wide), ("Hair", hair)] {
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let slot = |bottom: f64| {
            let mut p = seed_params(OpType::Slot.ordinal());
            if let OpParams::Slot { clearance_z, top_z, bottom_z, .. } = &mut p {
                (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0), Height::fixed(30.0), Height::fixed(bottom));
            }
            p
        };
        assert!(salted(&world, "Necked", &slot(10.0)), "the neck starts at Z18: stale");
        assert!(!salted(&world, "Necked", &slot(22.0)), "the flutes reach the top: kept");
        assert!(!salted(&world, "Wide", &slot(10.0)), "nothing but bands wider than the cutter: kept");
        assert!(salted(&world, "Hair", &slot(10.0)), "wider by no more than the tolerance, and law (c5) asks it the same: stale");
        assert!(!salted(&world, "Necked", &seed_params(OpType::Drill.ordinal())), "a Drill: kept");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9716::write(world, tool_name, setup, src, params, &mut h)"));
    }
}

#[cfg(test)]
#[path = "stamp_9716_neck_tests.rs"]
mod neck_tests;
