//! What stands of the stock in a setup with "Its own stock" in the same hold
//! (#8770). The rest reads such a setup as uncut, which is the safe side for a
//! path. A probe that states the work offset needs the real height: the part
//! was not moved, so the cuts of the setups before it are in it.
//!
//! [`cuts_behind_a_clip`] says which cuts count, for the stamp and for the
//! height, and the program sim itself cuts them: there is no second walk here.
//! - A suppressed operation is not in the program, so its cut is not there.
//! - A setup on another machine starts on its own block (#404), as the rest
//!   reads it: no cut crosses a machine change.
//!
//! Provenance: our own design; the walk is the one of the program sim.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{Chain, Entry, Segment, carry, chain_of_placed, passed};
use crate::rest::ahead::{Ahead, all_ahead_placed, digest_of};
use crate::stock_sim::route::blocks_differ;
use crate::stock_sim::{Dexel, TiltRead, active_folder_of, plan_placed_ops, refuse_unjudged};

/// The setups that the stock of `setup` passes with the cuts of the program in
/// them, from the block that it is made of, when a cut stands behind a clip, or
/// when the block there is not the one of the setup that the clip enters
/// (#8911: the setup of that block can have no operation).
/// `None` when the rest chain reads the same stock, with its own refusals.
///
/// # Errors
/// A cut that a refused carry takes on its way to the clip.
fn cuts_behind_a_clip(world: &World, name: &str, setup: Option<&str>) -> Result<Option<Vec<Segment>>, String> {
    let in_program = |n: &str| crate::model::find_by_name(world, n).is_some_and(|e| !crate::active_program::is_suppressed(world, &e));
    let consumer = crate::setup::effective(world, setup);
    let ahead = all_ahead_placed(world, name, false).into_iter().filter(|a| a.cut && a.setup != consumer && in_program(&a.name)).collect();
    let mut segments = passed(world, ahead, consumer);
    // While no clip counts, the own block of `start` is what stands.
    let (mut start, mut cut, mut behind_clip, mut refused) = (0, false, false, None);
    for i in 1..segments.len() {
        let (from, to) = (segments[i - 1].setup.as_deref(), segments[i].setup.as_deref());
        cut |= !segments[i - 1].ops.is_empty();
        let other_machine = || from.zip(to).is_some_and(|(from, to)| carry::one_machine(world, from, to).is_err());
        match carry::entry(world, from, to) {
            Ok(Entry::Clip) if !other_machine() => {
                behind_clip |= cut || blocks_differ(world, segments[start].setup.as_deref(), to);
                if !behind_clip {
                    // The same block, or a model inside it. No cut is before it.
                    start = i;
                }
            }
            Ok(Entry::Carry(turn)) => segments[i].turn = Some(turn),
            Ok(entry) => match taken_along(world, from, to).filter(|_| matches!(entry, Entry::Clip)) {
                // The cuts go with the part to the other machine, by a carry
                // that nothing can judge.
                Some(why) => (behind_clip, refused) = (behind_clip | cut, refused.or(Some(why))),
                None => (start, cut, behind_clip, refused) = (i, false, false, None),
            },
            Err(why) => refused = refused.or(Some(why)),
        }
    }
    match refused {
        Some(why) if behind_clip => Err(why),
        _ => Ok(behind_clip.then(|| segments.split_off(start))),
    }
}

/// The refusal of the carry that takes the part to the machine of `to`, when a
/// setup between the two takes what the one before it leaves.
fn taken_along(world: &World, from: Option<&str>, to: Option<&str>) -> Option<String> {
    let names = crate::setup::names(world);
    let at = |name: Option<&str>| names.iter().position(|n| Some(n.as_str()) == name);
    let way = names.get(at(from)?..=at(to)?)?;
    let change = way.windows(2).rfind(|w| carry::one_machine(world, &w[0], &w[1]).is_err())?;
    carry::entry(world, Some(&change[0]), Some(&change[1])).err()
}

#[cfg(test)]
thread_local!(static BEFORE_8911: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// `true` in a test only, which makes the stamp of a file from before #8911.
fn law_before_8911() -> bool {
    #[cfg(test)]
    let before = BEFORE_8911.get();
    #[cfg(not(test))]
    let before = false;
    before
}

/// The setup that the walk of [`standing_stock`] starts in (#9164). A block of a
/// setup before it is not in that stock, also when a cut of the program is before
/// it: a new block or a model inside another one moves the start.
pub(crate) fn standing_start(world: &World, name: &str, setup: Option<&str>) -> Option<String> {
    cuts_behind_a_clip(world, name, setup).ok().flatten()?.into_iter().next()?.setup
}

/// The digest of the program ahead, when a cut ahead stands in the stock of
/// `setup` behind a clip; `None` when the rest chain reads the same stock.
pub fn clipped_digest(world: &World, name: &str, setup: Option<&str>) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"camcraft-standing-v1");
    let segments = cuts_behind_a_clip(world, name, setup).unwrap_or_else(|why| {
        h.write(why.as_bytes());
        Some(Vec::new())
    })?;
    // #8911: a height made before it started on the block of the first cut.
    if segments.first().is_some_and(|s| s.ops.is_empty()) && !law_before_8911() {
        h.write(b"from-the-block-of-a-setup-with-no-cut-8911");
    }
    for s in segments {
        h.write(format!("{:?}", s.turn).as_bytes());
        h.write_u64(digest_of(&s.ops));
        h.write(s.setup.as_deref().unwrap_or("").as_bytes());
        if crate::operation::write_setup_stock(world, s.setup.as_deref(), &mut h).is_none() {
            h.write_u8(0xfe);
        }
        write_pattern_places(world, &s.ops, &mut h);
    }
    Some(h.finish())
}

/// The stock that the program sim enters `setup` with, where a cut or another
/// block stands behind a clip; `None` as for [`clipped_digest`]. The walk starts
/// on the block of the first segment, also when that setup cuts nothing.
/// The cell resolves the cutters and `finest`: the radius of the probe that reads
/// the height (#9266), or infinity.
/// A law asks for the covering read of a tilted turn (#9351).
///
/// # Errors
/// Each refusal of the program sim.
pub fn standing_stock(world: &World, name: &str, setup: Option<&str>, finest: f64, read: TiltRead) -> Result<Option<Dexel>, String> {
    let Some(segments) = cuts_behind_a_clip(world, name, setup)? else { return Ok(None) };
    let into = segments.last().and_then(|s| s.setup.clone()).ok_or("no setup")?;
    let ops: Vec<_> = segments.iter().flat_map(|s| &s.ops).filter_map(|a| crate::model::find_by_name(world, &a.name).map(|e| (a.name.clone(), e))).collect();
    let planned = plan_placed_ops(world, &ops)?;
    if planned.is_empty() && !ops.is_empty() && !all_disabled_folders(world, &ops) {
        return Err("the simulation cuts no operation before this setup".into());
    }
    refuse_unjudged(&planned)?;
    let first = planned.first().map(|p| crate::setup::effective(world, p.setup.as_deref()));
    let end = first.and_then(|first| segments.iter().position(|s| s.setup == first)).map_or(segments.len(), |i| i + 1);
    let lead = segments.into_iter().take(end).map(|s| s.setup).collect();
    carry::walk(world, &planned, lead, (Some(&into), read), false, finest)?.held.into_tops().map(Some)
}

/// The stock that would come into `setup` before `name` when another part lies in `from` (#9854): it starts on
/// the block of `from`, and only the cuts from there on are in it. `None` without a cut in a setup before
/// `from`: the program has nothing else to bring then.
///
/// # Errors
/// Each refusal of the program sim.
pub(crate) fn standing_from(world: &World, name: &str, from: &str, setup: &str, finest: f64) -> Result<Option<Dexel>, String> {
    let names = crate::setup::names(world);
    let at = |s: Option<&str>| names.iter().position(|n| Some(n.as_str()) == s);
    let in_program = |a: &Ahead| crate::model::find_by_name(world, &a.name).is_some_and(|e| !crate::active_program::is_suppressed(world, &e));
    let ahead: Vec<Ahead> = all_ahead_placed(world, name, false).into_iter().filter(|a| a.cut && a.setup.as_deref() != Some(setup) && in_program(a)).collect();
    if !ahead.iter().any(|a| at(a.setup.as_deref()) < at(Some(from))) {
        return Ok(None);
    }
    let later = ahead.iter().filter(|a| at(a.setup.as_deref()) >= at(Some(from)));
    let ops: Vec<_> = later.filter_map(|a| crate::model::find_by_name(world, &a.name).map(|e| (a.name.clone(), e))).collect();
    let planned = plan_placed_ops(world, &ops)?;
    refuse_unjudged(&planned)?;
    let first = planned.first().map_or_else(|| Some(setup.to_owned()), |p| crate::setup::effective(world, p.setup.as_deref()));
    let mut lead = vec![Some(from.to_owned())];
    if first.as_deref() != Some(from) {
        lead.extend(crate::stock_sim::route::route(world, Some(from), first.as_deref()));
    }
    carry::walk(world, &planned, lead, (Some(setup), TiltRead::Exact), false, finest)?.held.into_tops().map(Some)
}

fn all_disabled_folders(world: &World, ops: &[(String, flecs_ecs::prelude::Entity)]) -> bool {
    !ops.is_empty()
        && ops.iter().all(|(name, _)| {
            active_folder_of(world, name).is_some_and(|(_, def)| crate::pattern_folder::enabled_offsets(&def).is_empty())
        })
}

fn write_pattern_places(world: &World, ops: &[Ahead], h: &mut std::hash::DefaultHasher) -> bool {
    let pairs: Vec<_> = ops.iter().filter_map(|a| crate::model::find_by_name(world, &a.name).map(|e| (a.name.clone(), e))).collect();
    let placed = crate::posting::pattern::placed_sections(world, &pairs);
    let has_active_folder = pairs.iter().any(|(name, _)| active_folder_of(world, name).is_some());
    let changed = placed.len() != pairs.len() || placed.iter().any(|(_, _, shifts)| shifts.as_slice() != [[0.0; 3]]);
    if !has_active_folder && !changed {
        return false;
    }
    h.write(b"pattern-places-9266");
    for (name, _, shifts) in &placed {
        h.write_usize(name.len());
        h.write(name.as_bytes());
        h.write_usize(shifts.len());
        for s in shifts {
            for v in s {
                h.write_u64(v.to_bits());
            }
        }
    }
    for (name, e) in &pairs {
        if let Some((_, def)) = active_folder_of(world, name) {
            if let Some(why) = crate::pattern_folder::member_problem(world, name, e) {
                h.write(why.as_bytes());
            }
            if crate::pattern_folder::enabled_offsets(&def).is_empty() {
                h.write(b"no-enabled-copies-9266");
            }
        }
    }
    true
}

struct CarriedPlaced {
    chain: Chain,
    ahead: Vec<Ahead>,
    ops: Vec<(String, flecs_ecs::prelude::Entity)>,
}

/// Carried stock bounds paired with its top-down dexel grid.
pub type CarriedBody = (super::Bounds, Dexel);

fn carried_placed_ops(world: &World, name: &str, setup: Option<&str>) -> Result<CarriedPlaced, String> {
    let chain = chain_of_placed(world, name, setup)?;
    if !chain.crosses() {
        return Ok(CarriedPlaced { chain, ahead: Vec::new(), ops: Vec::new() });
    }
    let in_program = |n: &str| crate::model::find_by_name(world, n).is_some_and(|e| !crate::active_program::is_suppressed(world, &e));
    let ahead: Vec<_> = chain
        .ops()
        .filter(|a| a.cut && !a.suppressed && in_program(&a.name))
        .cloned()
        .collect();
    let ops = ahead
        .iter()
        .filter_map(|a| crate::model::find_by_name(world, &a.name).map(|e| (a.name.clone(), e)))
        .collect();
    Ok(CarriedPlaced { chain, ahead, ops })
}

/// The carried stock body entering `setup` before `name`, expanding active
/// pattern-folder copies (#9266); `None` when no cuts precede it on the chain.
/// The cell resolves the cutters and `tool_r`, as in `carried_stock_body`. The
/// setup probe reads it, so a tilted turn is read exactly (#9351).
///
/// # Errors
/// Each refusal of pattern placement expansion or program carry simulation.
pub fn carried_placed_body(world: &World, name: &str, setup: Option<&str>, tool_r: f64, block: super::Bounds) -> Result<Option<CarriedBody>, String> {
    let CarriedPlaced { chain, ops, .. } = carried_placed_ops(world, name, setup)?;
    if ops.is_empty() {
        return Ok(None);
    }
    let into = chain.segments.last().and_then(|s| s.setup.as_deref()).ok_or("no setup")?.to_owned();
    let planned = plan_placed_ops(world, &ops)?;
    if planned.is_empty() {
        if all_disabled_folders(world, &ops) {
            return Ok(None);
        }
        return Err("the simulation cuts no operation before this setup".into());
    }
    refuse_unjudged(&planned)?;
    let first = planned.first().map(|p| crate::setup::effective(world, p.setup.as_deref()));
    let end = first
        .and_then(|first| chain.segments.iter().position(|s| s.setup == first))
        .map_or(chain.segments.len(), |i| i + 1);
    let lead = chain.segments.into_iter().take(end).map(|s| s.setup).collect();
    let dex = carry::walk(world, &planned, lead, (Some(&into), TiltRead::Exact), false, tool_r)?
        .held
        .into_tops()?;
    let bounds = super::bounds_in(&dex, block)
        .ok_or_else(|| "setup-managed 'Probe work offset' has no verified incoming carried stock".to_owned())?;
    Ok(Some((bounds, dex)))
}

/// Digest of active pattern placements on carried stock ahead of `name`,
/// `None` when `clipped_digest` handles it or no cut ahead is patterned (#9266).
pub fn carried_placed_digest(world: &World, name: &str, setup: Option<&str>) -> Option<u64> {
    if cuts_behind_a_clip(world, name, setup).ok().flatten().is_some() {
        return None;
    }
    let CarriedPlaced { ahead, .. } = carried_placed_ops(world, name, setup).ok()?;
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"camcraft-carried-pattern-v1");
    h.write_u64(digest_of(&ahead));
    write_pattern_places(world, &ahead, &mut h).then(|| h.finish())
}

#[cfg(test)]
#[path = "standing_tests.rs"]
mod tests;
