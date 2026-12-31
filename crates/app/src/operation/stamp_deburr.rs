//! The scoped salts of Multi-Axis Deburr: each change to what that
//! generator emits (#5636 joined inner corners, #5638 run-out breaks past a
//! piece's ends, #5943 joined convex corners) makes a cache saved before it
//! read Stale once, and no other operation's stamp moves. A scoped salt is
//! used and not a `GENERATOR_OUTPUT_VERSION` bump, because the bump would
//! make the cache of every operation kind Stale for a change to one kind.
//! The next deburr change is one more entry in [`ERAS`].
//! Provenance: our own staleness design (`stamp`, the #3704 law); no
//! vendor material.

use std::hash::Hasher;

use super::OpParams;

/// The one salt of each saved era, oldest first: none before #5636, then
/// one salt per generator change. A digest writes only the salt of its own
/// era, so each older era's stamp is reproduced exactly. Never edit or
/// reorder an entry, only append.
const ERAS: &[&[u8]] = &[
    b"",
    b"multiaxis-deburr-loop-5636",
    b"multiaxis-deburr-runout-5638",
    b"multiaxis-deburr-convex-5943",
];

/// The Multi-Axis Deburr output version: the index of the era in force.
pub(super) const VERSION: usize = ERAS.len() - 1;

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved at an older deburr version.
    static VERSION_OVERRIDE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn version() -> usize {
    VERSION_OVERRIDE.with(std::cell::Cell::get).unwrap_or(VERSION).min(VERSION)
}

#[cfg(not(test))]
const fn version() -> usize {
    VERSION
}

/// The salt of the era in force, for a Multi-Axis Deburr op only.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !matches!(params, OpParams::MultiAxisDeburr { .. }) {
        return;
    }
    if let Some(salt) = ERAS.get(version()).filter(|s| !s.is_empty()) {
        h.write(salt);
    }
}

/// Test seam: run `f` with the digest of a document saved at deburr
/// version `v` (0 = before #5636, 1 = the #5636 era, 2 = the #5638 era,
/// before #5943).
#[cfg(test)]
pub(super) fn at_version<T>(v: usize, f: impl FnOnce() -> T) -> T {
    VERSION_OVERRIDE.with(|c| c.set(Some(v)));
    let out = f();
    VERSION_OVERRIDE.with(|c| c.set(None));
    out
}

#[cfg(test)]
#[path = "stamp_5636_tests.rs"]
mod deburr_loop_5636_tests;

#[cfg(test)]
#[path = "stamp_5943_tests.rs"]
mod deburr_convex_5943_tests;
