//! The suppression clause of the verification gate (#110 review B1): a
//! posted operation whose verdicts read the program ahead was generated
//! against every earlier same-setup cut, suppressed ones included. Left
//! out of the NC, that cut is never made - the later op's rapids and
//! full-engagement passes would land in stock nothing judged - so the
//! post refuses by name instead of assuming the part is already cut.
//! #5855: which pairs those are is `active_program`'s answer, shared with
//! the script and MCP `verify`; this file only words the refusal.
//!
//! Provenance: our own design notes (the rest-machining dependency of
//! `rest.rs` read back at post time); no vendor material consulted.

use flecs_ecs::prelude::World;

/// One line per (posted op, suppressed cut ahead of it) pair, in
/// program order. Empty when nothing suppressed cut ahead of an op that
/// reads the program ahead.
#[must_use]
pub(super) fn suppressed_problems(world: &World) -> Vec<String> {
    crate::active_program::suppressed_dependencies(world)
        .into_iter()
        .map(|d| {
            let (name, gone) = (d.name, d.gone);
            format!(
                "operation {name} was generated against the cut of suppressed {gone}; \
                 unsuppress {gone} or suppress {name} too"
            )
        })
        .collect()
}
