//! The first turn of a rotary operation in the report of the fixtures
//! (#9993): the tool goes to X/Y at A0 B0, and the rapid of move 1 turns it to
//! the first pose. The fixture walk starts move 1 on its own pose, so its
//! answer says nothing about that turn. The gate holds the post by the clause
//! of `operation::rotary_first_law`; this puts the same reading in
//! `get_fixture_findings`.
//!
//! Provenance: our own wiring; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::operation::rotary_first_law::{on_fixtures, OnFixtures};
use crate::verify::{FixturePart, Warning};

/// Adds each first turn that is not clear: a strike to `hits`, in program
/// order, and one that cannot be read to `unjudged`.
pub(super) fn add(world: &World, hits: &mut Vec<(String, Warning)>, unjudged: &mut Vec<String>) {
    let mut struck = false;
    for (name, found) in on_fixtures(world) {
        match found {
            OnFixtures::Struck => {
                // The walk can have a strike at the end of the same move.
                let there = |(n, w): &(String, Warning)| *n == name && matches!(w, Warning::FixtureHit { at: 0, .. });
                if !hits.iter().any(there) {
                    hits.push((name, Warning::FixtureHit { at: 0, fixture_part: FixturePart::Rapid }));
                    struck = true;
                }
            }
            OnFixtures::Unjudged(why) => unjudged.push(format!("{name}: {why}")),
        }
    }
    if struck {
        let order: Vec<String> = super::program_ops(world).unwrap_or_default().into_iter().map(|(name, _)| name).collect();
        let at = |w: &Warning| if let Warning::FixtureHit { at, .. } = w { *at } else { usize::MAX };
        hits.sort_by_key(|(name, w)| (order.iter().position(|n| n == name), at(w) != 0));
    }
}
