//! Why an operation is Stale when the program ahead of it changed.
//!
//! Provenance: our own design (M3.1 stage D), split out of `rest.rs` for
//! AGENTS.md's 400-line limit (#9101); no vendor implementation inspected.

use flecs_ecs::prelude::World;

use super::across::chain_of;

/// The staleness story re-machining adds to `stale_reason`'s list of
/// live questions - asked LAST, after every question the operation can
/// answer about its own inputs. If the dependent still reads Stale
/// with all of those clean, its rest digest moved, and the only terms
/// that can move are a cutting predecessor's path or atom: a never
/// generated predecessor contributes nothing (#6551). So naming the first
/// cutting predecessor IS the honest attribution, whether that
/// operation itself reads Ok (it was generated after the dependent
/// was) or Stale (something ahead moved it, or the batch simply has
/// not run). The order law above is what makes "ahead" mean what the
/// machine means.
///
/// #9101: a member of a pattern folder whose copy 1 is off cuts nothing
/// here, so no cutting predecessor tells of it: the sentence names it too.
pub fn prior_stale(world: &World, name: &str, setup: Option<&str>) -> Option<String> {
    if let Some(why) = super::copy_gap::stale(world, name, setup) {
        return Some(why); // #9212
    }
    let chain = match chain_of(world, name, setup, false) {
        Ok(c) => c,
        Err(e) => return Some(e),
    };
    let crosses = chain.crosses();
    let origin = chain.origin().map(str::to_owned);
    let ops: Vec<_> = chain.into_ops();
    let off = crate::pattern_folder::off_their_place(world, Some(name));
    if let Some(a) = ops.iter().find(|a| off.contains(&a.name)) {
        return Some(format!(
            "operation '{}' ahead of it is in a pattern folder with copy 1 off, so the program does not cut it at its own place, or a different operation ahead of it changed - regenerate the program in order",
            a.name
        ));
    }
    match ops.into_iter().find(|a| a.cut) {
        Some(a) if crosses => Some(format!(
            "operation '{}' ahead of it in the program, or a setup the stock is carried through, changed - regenerate the program in order",
            a.name
        )),
        Some(a) => Some(format!(
            "operation '{}' ahead of it in the program changed - regenerate the program in order",
            a.name
        )),
        None if crosses => Some(format!(
            "the stock carried from setup '{}' changed - regenerate the program in order",
            origin.unwrap_or_default()
        )),
        None => None,
    }
}
