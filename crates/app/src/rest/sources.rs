//! The earlier operations that supply a rest reading's stock, by name (#6386).
//! Provenance: our own design over the rest chain of `across.rs`; no vendor
//! material consulted.

use std::cell::Cell;

use flecs_ecs::prelude::World;

use super::ahead::Ahead;
use super::chain_of;
use super::copies::Credited;

thread_local! {
    static WALKS: Cell<u64> = const { Cell::new(0) };
}

/// How many times this thread walked the chain for the names (a counter for
/// the frame-cost test of the UI: a still frame walks none).
#[must_use]
pub fn rest_source_walks() -> u64 {
    WALKS.with(Cell::get)
}

/// The refusal that the previous-operations reading of `ops` meets: a turning
/// pass other than nose-cut Facing (or any pass on a lathe setup) leaves a
/// removal that the column grid cannot read (#89). `prior_plan` and the names
/// below call this one test, so the page never names an operation that the
/// reading refuses.
pub(super) fn turning_refusal<'a>(world: &World, setup: Option<&str>, mut ops: impl Iterator<Item = &'a Ahead>) -> Option<String> {
    // #89: the grid credits an undercut or ID groove with everything above
    // it. Only nose-cut Facing proves its turn removes the whole column.
    let lathe = crate::machine::kind_of_setup(world, setup) == crate::machine::Kind::Lathe;
    let facing = |a: &Ahead| a.kind == crate::operation::OpType::Facing && a.nose.is_some();
    let turning = |a: &Ahead| a.kind.info().family() == crate::operation::Family::Turn;
    ops.find(|a| !facing(a) && (lathe || turning(a))).map(|a| {
        format!("operation '{}' ahead is a turning pass other than facing - the column grid cannot read its removal", a.name)
    })
}

/// The names of the earlier operations whose cut the rest reading of `name`
/// is computed from, in program order: the generator's own chain (`chain_of`,
/// across carried setups) filtered on `cut`, the filter that `prior_digest`
/// and the staged simulation use, so an operation that cut nothing (never
/// generated, empty path, probe) is not a source. `Err` is the refusal that
/// the reading meets: a carry that cannot be made, or a turning pass.
pub fn rest_sources(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<String>, String> {
    WALKS.with(|w| w.set(w.get() + 1));
    let chain = match super::copies::credited(world, name, setup, false)? {
        Credited::Whole(chain) => chain,
        Credited::Copies(..) => chain_of(world, name, setup, false)?,
    };
    let ops: Vec<Ahead> = chain.into_ops().into_iter().filter(|a| a.cut).collect();
    if let Some(why) = turning_refusal(world, setup, ops.iter()) {
        return Err(why);
    }
    Ok(ops.into_iter().map(|a| a.name).collect())
}
