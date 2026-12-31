//! The scoped salt of #9814 and #9822. The laws (c), (c4) and (c5) did not read a Trace or an Engrave of the outline of the stock,
//! or of a part with raw stock over it. So a cache made before can hold a neck, a shank or a holder that goes through solid stock on a
//! feed, with a clean verdict. It reads Stale once and cannot post. Only an op whose shank or holder can go under the top of its stock
//! is salted. The heights and the unknown cases are those of [`super::stamp_9000`]. An edge follow takes its depth from its edge, not
//! from Bottom, so each one with a shank or a holder is salted. So is each one that is read at the copies of a folder or beside a block
//! of another folder (#9342): that block can stand higher along the tool than the stock of the op. So is each one on a carried round, whose
//! true top is over its mesh (#9412). An op on a sketch, and one in a setup with no stock, keeps its stamp:
//! the mark law alone judges its stack.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9000 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Whether the reach laws read the stock under this op, as `generate` selects the mode: no drawn profile, and a stock in the setup.
/// A stock source without a stock is refused at generation; it is salted all the same.
pub(in crate::operation) fn judged_on_stock(world: &World, setup: Option<&str>, src: &SrcRef) -> bool {
    let stock = matches!(src, SrcRef::Stock) || crate::setup_stock::uses_carried_stock(world, setup) || crate::setup::stock_entity(world, setup).is_some();
    stock && crate::sketch_model::source_profiles(world, src).is_empty()
}

/// Whether the setup takes a declared round from the setup before. The height test reads the top of its mesh, and the laws the true top,
/// which is higher where a side of the mesh is on top (#9412). So no height is asked there.
pub(in crate::operation) fn on_a_carried_round(world: &World, setup: Option<&str>) -> bool {
    let shape = || crate::setup_stock::effective_stock_entity(world, setup).and_then(|e| crate::model::stock_def_of(world, &e));
    crate::setup_stock::uses_carried_stock(world, setup) && matches!(shape(), Some(crate::stock::StockShape::Cylinder { .. }))
}

/// Write the salt into `h` where a band of the shank or the holder can enter the stock that stands round a Trace or an Engrave. `beside`: its feeds
/// are read at a copy too, or beside a block of another folder ([`super::stamp_9001`]).
pub(in crate::operation) fn write(
    world: &World,
    tool_name: &str,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    beside: bool,
    h: &mut std::hash::DefaultHasher,
) {
    if skip_salt() || !matches!(params, OpParams::Trace { .. } | OpParams::Engrave { .. }) || !judged_on_stock(world, setup, src) {
        return;
    }
    let enters = if beside || on_a_carried_round(world, setup) || matches!(params, OpParams::Trace { edge: Some(_), .. }) {
        super::stamp_9000::has_band(world, tool_name, params)
    } else {
        super::stamp_9000::under_the_top(world, tool_name, setup, src, params, |_, _| true)
    };
    if enters {
        h.write(b"mark-in-the-stock-9814-9822");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_STOCK_MARK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_STOCK_MARK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_9814_tests.rs"]
mod tests;
