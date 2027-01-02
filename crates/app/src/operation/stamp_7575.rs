//! The scoped salt of #7575: the rotary verify reads the flute against
//! the part now, so a cache judged before it may hold a clean verdict on
//! a program that gouges. Each rotary kind's cache reads Stale once. The
//! machine's chain is not in the salt: the live gate reads it
//! (`rotary_live`, #7667). No other kind's stamp moves.
//! Provenance: our own staleness design (`stamp`, the scoped-salt
//! pattern of #7117 and #7342); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #7575 salt for a rotary kind.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if super::rotary_law::rotary_tolerance(params).is_none() || skip_salt() {
        return;
    }
    h.write(b"rotary-flute-7575");
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_7575_tests.rs"]
mod tests;
