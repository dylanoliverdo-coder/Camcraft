//! The setups that the rest chain goes through (#318), and the ones that it
//! does not stop at (#9143).
//!
//! The program sim goes from cut to cut. An operation that it leaves out (a
//! probe, a torch, a wire, a suppressed operation) is no step of it, so the
//! stock does not stop in a setup that has only such operations. The chain
//! follows the same steps. If it stopped there, it could end at the own block
//! of a later setup, where the sim and the check of the old copies
//! (`setup_stock_copy`) carry the real block past.
//!
//! - **An operation that is no step and cut nothing is not in the chain.**
//! - **One that is no step and has a cut on record** stays while the chain
//!   reaches its cut. When the chain ends after it, the chain does not read the
//!   cut, and goes past its setup. This is a suppressed operation, and the post
//!   is held for its cut by name (`active_program::suppressed_dependencies`).
//!   It is a waterjet or laser operation too: the stock verdict of a program
//!   with one is refused.
//! - **An operation of the sim that has no credit here** (an undercut head) is
//!   a step in both.
//! - **A refusal is not passed.** The chain first asks each boundary with every
//!   operation as a stop. A carry that is refused there, for example into a
//!   left-out setup on a different machine, refuses the chain. Only a setup that
//!   the stock passes (#9181, `setup_stock::passes`: a different machine, and it
//!   cuts nothing) is not asked. The stock walk has the same test. It reads the
//!   path and not the credit, so a torch or an undercut head with a path refuses.
//!
//! Provenance: our own design; the steps are the ones of the program sim.

use flecs_ecs::prelude::World;

use super::{chain_of, Ahead, CarryTurn, Chain, Segment};
use crate::rest::ahead::{ahead_of, all_ahead};

/// The program ahead of `name`, one segment for each setup that the stock
/// passes; the last one is the consumer's. A setup with no operation has an
/// empty segment. Each operation is a stop, also one that the sim leaves out.
pub(super) fn all_segments(world: &World, name: &str, setup: Option<&str>, with_moves: bool) -> Vec<Segment> {
    passed(world, all_ahead(world, name, with_moves), crate::setup::effective(world, setup))
}

/// [`all_segments`], keeping active pattern-folder members whose copy 1 is off (#9266).
pub(super) fn all_segments_placed(world: &World, name: &str, setup: Option<&str>, with_moves: bool) -> Vec<Segment> {
    passed(world, crate::rest::ahead::all_ahead_placed(world, name, with_moves), crate::setup::effective(world, setup))
}

/// The operations of `segments`, without the ones of a setup that the stock passes
/// on its way to the consumer, the last segment (#9181).
pub(super) fn stops_of(world: &World, segments: Vec<Segment>) -> Vec<Ahead> {
    let consumer = segments.last().and_then(|s| s.setup.clone());
    let passes = |s: &Segment| s.setup.as_deref().zip(consumer.as_deref()).is_some_and(|(from, to)| crate::setup_stock::passes(world, from, to));
    segments.into_iter().filter(|s| !passes(s)).flat_map(|s| s.ops).collect()
}

/// The operations of `segments` that are a step of the sim or have a cut on record.
pub(super) fn steps_of(segments: Vec<Segment>) -> Vec<Ahead> {
    segments.into_iter().flat_map(|s| s.ops).filter(|a| a.step || a.cut).collect()
}

/// [`all_segments`] for the operations `ahead`, in program order.
pub(super) fn passed(world: &World, ahead: Vec<Ahead>, consumer: Option<String>) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for a in ahead {
        match segments.last_mut() {
            Some(s) if s.setup == a.setup => s.ops.push(a),
            _ => segments.push(Segment { setup: a.setup.clone(), turn: None, ops: vec![a] }),
        }
    }
    if segments.last().is_none_or(|s| s.setup != consumer) {
        segments.push(Segment { setup: consumer, turn: None, ops: Vec::new() });
    }
    let mut passed: Vec<Segment> = Vec::with_capacity(segments.len());
    for s in segments {
        let mut way = crate::stock_sim::route::route(world, passed.last().and_then(|p| p.setup.as_deref()), s.setup.as_deref());
        way.pop();
        passed.extend(way.into_iter().map(|setup| Segment { setup, turn: None, ops: Vec::new() }));
        passed.push(s);
    }
    passed
}

/// Takes out the operations of the last setup before `start`, where the chain
/// ends, when none of them is a step of the program sim. `true` when it did:
/// the way of the stock is then another one, and the caller asks again.
pub(super) fn skip_before(segments: &mut [Segment], start: usize) -> bool {
    let last = segments.iter_mut().take(start).rfind(|s| !s.ops.is_empty());
    let Some(last) = last.filter(|s| s.ops.iter().all(|a| !a.step)) else { return false };
    last.ops.clear();
    true
}

/// The suppressed operations (#110) ahead of `name` in its setup that
/// cut something: the program `name` was generated against holds their
/// cut (this walk has no suppressed filter - by design, the mask is
/// what WAS planned), so posting `name` without them would rapid and
/// slot into stock nothing judged. Never-cutting ones (never
/// generated, an empty path, a probe) are not named: they removed no
/// material `name` could have assumed gone.
#[must_use]
pub fn suppressed_cuts_ahead(world: &World, name: &str, setup: Option<&str>) -> Vec<String> {
    // Across every carried setup boundary too (#318); a refused carry
    // refuses generation, so the same-setup walk is what stands then.
    chain_of(world, name, setup, false)
        .map(Chain::into_ops)
        .unwrap_or_else(|_| ahead_of(world, name, setup, false))
        .into_iter()
        .filter(|a| a.cut && a.suppressed)
        .map(|a| a.name)
        .collect()
}

/// The suppressed operations (#110) whose cut is in the body that the setup of
/// `name` is entered with. A tilted operation reads this body (#319), and it
/// does not read the cuts of its own setup. A refused carry refuses generation.
#[must_use]
pub fn suppressed_cuts_carried_in(world: &World, name: &str, setup: Option<&str>) -> Vec<String> {
    let Ok(mut chain) = chain_of(world, name, setup, false) else { return Vec::new() };
    chain.segments.pop();
    chain.into_ops().into_iter().filter(|a| a.cut && a.suppressed).map(|a| a.name).collect()
}

/// #9330: the turns that the body takes on its way into the setup of `name`.
///
/// # Errors
/// A refused carry.
pub fn carried_turns(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<CarryTurn>, String> {
    Ok(chain_of(world, name, setup, false)?.segments.iter().filter_map(|s| s.turn).collect())
}
