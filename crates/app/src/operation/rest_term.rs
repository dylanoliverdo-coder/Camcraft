//! #6387 slice 3: the program-ahead term of an operation's stamp, kept
//! apart so that an edit state can say "only the program ahead moved".
//! The stamp itself is untouched: the post gate still reads the one digest.
//! Provenance: our own bookkeeping over our own stamp; no HSMWorks material.
//!
//! A stamp is one hash, so it cannot say which input moved. This module
//! remembers, for each stamp that this thread computed, the program-ahead
//! term that went into it. Later, [`only_rest_moved`] computes the stamp
//! again with the OLD term in place of the live one. Only when that
//! equals the stored stamp has nothing but the program ahead moved. A
//! missing or wrong memory can never give that answer: the check is a
//! recomputation, so the failure mode is the stricter "regenerate" word.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::operation::GenStamp;

/// Memory limit: past it the map restarts, which only costs the
/// stricter word for older stamps.
const MEMO_LIMIT: usize = 4096;

thread_local! {
    /// The term to write in place of the live one (a recomputation).
    static OVERRIDE: Cell<Option<Option<u64>>> = const { Cell::new(None) };
    /// The live term of the stamp that is being computed now.
    static LAST: Cell<Option<Option<u64>>> = const { Cell::new(None) };
    /// Stamp -> the program-ahead term that it was computed with.
    static MEMO: RefCell<HashMap<u64, Option<u64>>> = RefCell::new(HashMap::new());
}

/// The digest site of `stamp_full`: the override while one is set,
/// else the live term, which is also noted for [`note`]. A term that
/// holds more than the program ahead is never noted: a chain that crosses
/// a carried setup boundary also hashes the origin stock, the turns and
/// the carry refusal (rest/across.rs), so it cannot say "only the earlier
/// operations changed". Such an operation reads `Regenerate`.
pub(in crate::operation) fn term(world: &World, op_name: &str, setup: Option<&str>, live: impl FnOnce() -> Option<u64>) -> Option<u64> {
    if let Some(forced) = OVERRIDE.with(Cell::get) {
        return forced;
    }
    let v = live();
    let pure = v.is_none() || !crate::rest::crosses_setup(world, op_name, setup);
    LAST.with(|l| l.set(pure.then_some(v)));
    v
}

/// Start of a stamp computation that [`note`] ends.
pub(in crate::operation) fn begin() {
    LAST.with(|l| l.set(None));
}

/// Remember the live term of `stamp`. A recomputation with an override
/// is no record and writes nothing.
pub(in crate::operation) fn note(stamp: Option<GenStamp>) {
    if OVERRIDE.with(Cell::get).is_some() {
        return;
    }
    let (Some(stamp), Some(rest)) = (stamp, LAST.with(Cell::take)) else {
        return;
    };
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= MEMO_LIMIT {
            m.clear();
        }
        m.insert(stamp.0, rest);
    });
}

/// Restores the override on drop, also when the computation unwinds.
struct Forced(Option<Option<u64>>);

impl Drop for Forced {
    fn drop(&mut self) {
        OVERRIDE.with(|o| o.set(self.0));
    }
}

/// True when the stored stamp of `entity` is the stamp of the live inputs
/// with ONLY the program-ahead term changed. False when the stamp was
/// never seen by this thread (a reopened project), when another input
/// moved too, and when the operation has no stamp.
#[must_use]
pub(in crate::operation) fn only_rest_moved(world: &World, entity: &Entity) -> bool {
    let Some(op) = model::operation_of(world, entity) else {
        return false;
    };
    let Some(stored) = op.stamp else {
        return false;
    };
    let Some(old) = MEMO.with(|m| m.borrow().get(&stored.0).copied()) else {
        return false;
    };
    let name = model::name_of(world, entity).unwrap_or_default();
    // The chain may cross a setup boundary NOW though it did not when the
    // stamp was stored (a setup link, a hold or an order change): its term
    // then holds more than the program ahead.
    if crate::rest::crosses_setup(world, &name, op.setup.as_deref()) {
        return false;
    }
    let _restore = Forced(OVERRIDE.with(|o| o.replace(Some(old))));
    crate::operation::op_stamp(world, &op, &name) == Some(stored)
}

#[cfg(test)]
#[path = "rest_term_7441_tests.rs"]
mod credit_tests;
