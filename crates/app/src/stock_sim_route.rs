//! The setups that the stock passes on its way into a setup (#8770).
//!
//! The program sim and the rest go from operation to operation, so a setup
//! with no operation was in neither. Two such setups state the stock that a
//! later one stands on:
//!
//! - **The setup that an old copy was made from.** A setup that takes what the
//!   one before it leaves holds a copy of that block. When the copy is old, the
//!   stock starts on the real block.
//! - **A setup with its own stock**, between two others: a new block in a
//!   different hold, whatever its size, or a clip in the same hold to a block
//!   that the user set.
//!
//! How a stock enters a setup depends on the setup directly before it. So the
//! way is each setup, one after the other, or the one step when that step gives
//! the same stock. It jumps over one kind only: a setup on another machine that
//! cuts nothing (#9181, `setup_stock::way`). The program never goes there.
//!
//! In each other case the way is the one step that it was, so the paths, the
//! stamps and the verdicts of such a document stay.
//! Provenance: our own design; plain re-clamp practice.

#[path = "stock_sim_old_copy.rs"]
mod old_copy;

use flecs_ecs::prelude::World;

use crate::setup_stock::{self, StockSource};

/// How a setup gets its stock from a setup before it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Carry,
    Clip,
    NewBlock,
}

fn kind(world: &World, from: &str, to: &str) -> Kind {
    match setup_stock::entering(world, from, to) {
        StockSource::FromPrevious => Kind::Carry,
        StockSource::Own if setup_stock::same_hold(world, from, to) => Kind::Clip,
        StockSource::Own => Kind::NewBlock,
    }
}

/// The setup whose block comes into `names[to]` in the place of the body that was last cut in `names[from]`
/// (#9854): the last one on the way that takes a new block. `None` when the way has only clips and carries:
/// then that body comes in, also past a setup with an own stock that somebody picked.
pub(crate) fn new_block_on_the_way(world: &World, names: &[String], from: usize, to: usize) -> Option<usize> {
    let mut frame = from;
    way(world, names, from, to).unwrap_or_else(|| vec![to]).into_iter().fold(None, |new, i| {
        let is_new = kind(world, &names[frame], &names[i]) == Kind::NewBlock;
        frame = i;
        if is_new { Some(i) } else { new }
    })
}

/// The last setup after `from` up to `to` whose own stock somebody picked, and the setup before it (#9854).
/// Another part lies there then, also where the simulation brings the body of before past it.
pub(crate) fn picked_on_the_way(world: &World, from: Option<&str>, to: &str) -> Option<(String, String)> {
    let names = crate::setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let (first, last) = (from.map_or(Some(0), at)?, at(to)?);
    let picked = (first + 1..=last).rev().find(|i| setup_stock::stored(world, &names[*i]) == Some(StockSource::Own))?;
    setup_stock::same_hold(world, &names[picked - 1], &names[picked]).then(|| (names[picked - 1].clone(), names[picked].clone()))
}

/// The setups that the stock enters after `frame`, in order; the last one is
/// `to`. With no `frame` the program starts: the first one is the setup whose
/// block it starts on.
pub(crate) fn route(world: &World, frame: Option<&str>, to: Option<&str>) -> Vec<Option<String>> {
    let Some(name) = to else { return vec![None] };
    let way = match frame {
        None => from_the_start(world, name),
        Some(from) => between(world, from, name),
    };
    way.unwrap_or_else(|| vec![name.to_owned()]).into_iter().map(Some).collect()
}

/// Whether the stock goes from `from` into `to` in one carry (#8830). It then
/// passes no block of a setup between them, and is clipped to none.
pub(crate) fn carries_past(world: &World, from: &str, to: &str) -> bool {
    kind(world, from, to) == Kind::Carry && between(world, from, to).is_none()
}

/// Whether a clip from the block of `from` to the own block of `to` can leave
/// another stock than the block of `to` (#8911). A model that is all inside the
/// block of `from` is what the clip leaves.
pub(crate) fn blocks_differ(world: &World, from: Option<&str>, to: Option<&str>) -> bool {
    from.zip(to).is_some_and(|(from, to)| !old_copy::model_inside(world, from, to) && old_copy::differs(world, from, to))
}

/// Whether the own block of `to` is another one than the own block of `from`. This is not what a clip leaves
/// ([`blocks_differ`]): a block at another place meets no clip, so a model inside of `from` is another block there (#9445).
pub(crate) fn is_another_block(world: &World, from: &str, to: &str) -> bool {
    old_copy::differs(world, from, to)
}

fn from_the_start(world: &World, name: &str) -> Option<Vec<String>> {
    if !old_copy::is_old(world, Some(name)) {
        return None;
    }
    let mut way = vec![name.to_owned()];
    while setup_stock::uses_carried_stock(world, Some(&way[0])) {
        let Some(before) = setup_stock::stop_before(world, &way[0]) else { break };
        way.insert(0, before);
    }
    Some(way)
}

/// Whether `setup` takes its stock over and the saved block is not that stock
/// now (#8681). The caller already holds the origin and the turn, so the grid
/// does not walk them again. The grid then reads the real block, in this frame.
pub(crate) fn carried_copy_is_old(
    world: &World,
    setup: Option<&str>,
    origin: &str,
    turn: crate::schema::Location,
) -> bool {
    old_copy::is_old_turned(world, setup, origin, turn)
}

/// Each setup after `from`, when the one step from `from` to `name` gives a
/// different stock; `None` when it gives the same.
fn between(world: &World, from: &str, name: &str) -> Option<Vec<String>> {
    let names = crate::setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let way = way(world, &names, at(from)?, at(name)?)?;
    Some(way.into_iter().map(|i| names[i].clone()).collect())
}

/// [`between`] by the places in `names`, the setups in their order. The way can
/// have gaps: a setup on another machine that cuts nothing is not on it (#9181,
/// `setup_stock::way`). The tests run on the way itself, `1..last`.
fn way(world: &World, names: &[String], a: usize, b: usize) -> Option<Vec<usize>> {
    let full = setup_stock::way(world, &names[a], &names[b])?;
    let last = full.len().saturating_sub(1);
    if last < 2 {
        return None;
    }
    let (from, name) = (names[a].as_str(), names[b].as_str());
    let other = |i: usize| old_copy::own_other_block(world, &full[i - 1], &full[i]);
    let own_stock_between = (1..last).any(|i| match kind(world, &full[i - 1], &full[i]) {
        Kind::NewBlock => true,
        Kind::Clip => other(i),
        Kind::Carry => false,
    });
    let last_differs = || match (kind(world, &full[last - 1], name), kind(world, from, name)) {
        (Kind::NewBlock, Kind::NewBlock) | (Kind::Clip, Kind::Clip) | (Kind::Carry, Kind::Carry) => false,
        (Kind::Clip, Kind::Carry) => other(last),
        // The own block of `name` is not read by a carry. While it is a right
        // copy, the clip to it gives the same stock.
        (Kind::Carry, Kind::Clip) => old_copy::is_old(world, Some(name)),
        _ => true,
    };
    (own_stock_between || last_differs()).then(|| full[1..].iter().filter_map(|n| names.iter().position(|m| m == n)).collect())
}
