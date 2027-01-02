//! The live first-traverse read of a member of a pattern folder (#9212). It is read as an operation in no folder first, and each verdict
//! of that read stands. Then it is read with the copies, which can add one: their stock can be another one, and clears none. An operation
//! in no folder is read two times too, where a folder of others shows a block that it does not know alone (#9377). A copy of its own can
//! stand on a block that no other folder shows, so each place past the first one asks for the second read.
//! Provenance: our own design notes.

use flecs_ecs::prelude::World;

use super::super::Operation;
use super::{Live, Merged, live_over, merge};
use crate::cl::Toolpath;
use crate::geometry::Point3;
use crate::verify::Warning;

/// [`merge`] of the live read, and for a member of a folder of the two reads;
/// then the rotary flute pass on the mounted chain ([`super::super::rotary_live`]).
pub(super) fn merged(world: &World, op_name: &str, op: &Operation, path: &Toolpath, cached: &[Warning], script: Option<&str>) -> Merged {
    let read = || merge(live_warnings(world, op_name, op, path, script), cached);
    let mut first = crate::rest::as_alone(read);
    let setup = op.setup.as_deref();
    // Blocks that cannot be read are no proof that there is none.
    if !crate::rest::same_as_alone(world, op_name, setup) || crate::rest::blocks_past_the_first(world, op_name, setup) != Ok(Vec::new()) {
        let more = read();
        add(&mut first.warnings, more.warnings);
        first.held = first.held.or(more.held);
    }
    // #7667: the rotary flute pass on the chain that is mounted now.
    super::super::rotary_live::add(world, op_name, op, path, &mut first.warnings);
    // #9847: the way out that the post writes is no move of the path. It is read on
    // its own, so a live read that cannot complete does not hide it.
    let up = super::super::tilted_retract::judge(world, op_name, op, path, script, &first.warnings);
    first.warnings.extend(up);
    // #10179: no read of the path knows the spindle nose.
    first.warnings.extend(super::super::nose_in_stock::judge(world, op_name, op, path));
    first
}

/// Adds the verdicts `more` that `all` does not have. The two reads can each name a height that is clear of the turn of the head
/// (#9727), and the lower one is not clear in the other read: one finding stays, with the higher one, or with none.
fn add(all: &mut Vec<Warning>, more: Vec<Warning>) {
    for w in more {
        let same = all.iter_mut().find_map(|have| match (have, &w) {
            (Warning::HeadTurnHit { at, fixture, clear_mm, .. }, Warning::HeadTurnHit { at: a, fixture: f, clear_mm: c, .. }) if at == a && fixture == f => Some((clear_mm, *c)),
            _ => None,
        });
        if let Some((have, new)) = same {
            *have = have.zip(new).map(|(a, b)| a.max(b));
        } else if !all.contains(&w) {
            all.push(w);
        }
    }
}

/// The live read over the stock that stands in the setup (#9164).
fn live_warnings(world: &World, op_name: &str, op: &Operation, path: &Toolpath, script: Option<&str>) -> Option<Live> {
    live_over(world, op_name, op, path, script, || super::super::standing_top::corners(world, op_name, op.setup.as_deref()))
}

/// The height of the first rapid and the top of the block with these `corners`,
/// where the rapid does not come in above it (#9357).
pub(in super::super) fn low_over(world: &World, op_name: &str, op: &Operation, path: &Toolpath, corners: &[Point3]) -> Option<(f64, f64)> {
    let read = |over: &[Point3]| live_over(world, op_name, op, path, None, || over.to_vec()).map(|live| live.warns).unwrap_or_default();
    let alone = read(&[]);
    read(corners).into_iter().filter(|w| !alone.contains(w)).find_map(|w| match w {
        Warning::FirstTraverseLow { height_mm, top_mm, fixture: false, .. } => Some((height_mm, top_mm)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_two_reads_of_the_turn_the_higher_clear_height_stays() {
        let hit = |fixture, clear_mm| Warning::HeadTurnHit { at: 0, height_mm: 43.0, fixture, clear_mm };
        let low = Warning::FirstTraverseLow { at: 0, height_mm: 43.0, top_mm: 60.0, fixture: false, tilted: false, lathe: false };
        for (one, two, want) in [(Some(47.0), Some(90.0), Some(90.0)), (Some(90.0), Some(47.0), Some(90.0)), (Some(47.0), None, None), (None, Some(47.0), None)] {
            let mut all = vec![low, hit(false, one)];
            add(&mut all, vec![low, hit(false, two), hit(true, Some(50.0))]);
            assert_eq!(all, [low, hit(false, want), hit(true, Some(50.0))]);
        }
    }
}
