//! The places of the program where an operation itself is not cut (#9280, #9299, #9356, #9431).
//!
//! A pattern folder can cut on more than one block. So a place where only an operation ahead of another folder cuts shows that a
//! block can stand there. That is so for an operation with copies of its own, and for one that is cut at its own place only.
//! An operation of another folder that comes later shows its blocks too: they stand from the start of the program ([`shown_outside`]).
//! That goes on in each later setup that carries the stock on: its folders are read back through the turns of the carry (#9356).
//! A setup with its own stock in the same hold moves nothing. What stands there stays, so its folders show their blocks too, and the
//! ones of the setups before it show theirs to it (#9431).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::{EntityViewGet, World};

use super::across::{Chain, chain_of};
use super::ahead::Ahead;
use super::copies::{MOST_COPIES, Placing, V, back, near, sub, turned, turns_after};
use super::on_the_table::{cut_behind, cuts_behind, narrowed};
use super::plate::{Rect, a_step_short, in_one_block};
use crate::stock_sim::CarryTurn;
use crate::stock_sim::carry::{Entry, entry, one_machine};

/// What proves that a copy at a place is on the part of the first place. From the strictest on: a part only gets smaller, and one that
/// goes over two places at the end did so at the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Proof {
    /// As [`Proof::Part`]. The box that the setup declares holds the place too. It is only here where a setup before the chain cut the part, and
    /// for the readers of [`blocks_of_others_at`] where that can have made it narrower: else the uncut box is the proof.
    OwnBox,
    /// The part as the setups before left it ([`super::OnTheTable`]).
    Part,
    /// The same, read in the setup that the chain starts in: the setups before it cut the part.
    Start,
    /// The uncut block.
    Uncut,
}

/// `a` is in the program with a path, so a block can stand at each of its places. `Ahead::cut` is less: it is false too for a tool that
/// gets no credit for what it cut (`credit::of`: a T-slot cutter), and for an operation whose copy 1 is off (#9101).
pub(super) fn shows(world: &World, a: &Ahead) -> bool {
    let posted = || {
        let e = crate::model::find_by_name(world, &a.name)?;
        crate::model::operation_of(world, &e).filter(|op| !op.suppressed)?;
        e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| !t.path.moves.is_empty())
    };
    a.cut || posted().unwrap_or(false)
}

/// Where the operations ahead of the other folders are, in the frame of the operation: those that `takes` accepts. With each place,
/// is it one of the first setup? No part is narrower there than the uncut block.
pub(super) fn cut_ahead(p: &Placing, chain: &Chain, turns: &[Vec<CarryTurn>], takes: impl Fn(&Ahead) -> bool) -> Vec<(V, bool)> {
    let ops = chain.segments.iter().zip(turns).enumerate().flat_map(|(i, (s, t))| s.ops.iter().map(move |a| (a, t, i == 0)));
    ops.filter(|(a, ..)| takes(a) && !p.with(a)).flat_map(|(a, t, first)| p.places(a).into_iter().map(move |v| (turned(t, v), first))).collect()
}

/// The places of [`cut_ahead`] and of [`shown_outside`] where `name` is not cut itself, each with what proves that it is on the first
/// part. A setup with its own stock in the same hold starts a chain, but the setups before it can have cut what stands there (#9431):
/// then that part is the proof, also for a place on the box that the setup declares.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn blocks_of_others_at(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<(V, Proof)>, String> {
    let mut all = blocks_at(world, name, setup, false)?;
    if all.iter().any(|(_, proof)| *proof == Proof::OwnBox) && !cuts_behind(world, name, setup) {
        all.retain(|(_, proof)| *proof != Proof::OwnBox);
    }
    Ok(all)
}

/// [`blocks_of_others_at`], and the other copies of `name` itself. A copy of its own shows a block as each other place does: it is no
/// proof that the place is on the first one. The first traverse asks this (#9377): it can go over each block on the table.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn blocks_past_the_first(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<(V, Proof)>, String> {
    blocks_at(world, name, setup, true)
}

/// `own`: with the other copies of `name`.
fn blocks_at(world: &World, name: &str, setup: Option<&str>, own: bool) -> Result<Vec<(V, Proof)>, String> {
    let p = Placing::of_each(world, name);
    if p.no_others() && !(own && p.own.iter().any(|(_, c)| !near(*c, [0.0; 3]))) {
        return Ok(Vec::new());
    }
    let chain = chain_of(world, name, setup, false)?;
    let ahead = cut_ahead(&p, &chain, &turns_after(&chain), |a| shows(world, a));
    let cut_behind = !cut_behind(world, &chain).is_empty();
    let proof = |first: bool| match (first, cut_behind) {
        (false, _) => Proof::Part,
        (true, true) => Proof::Start,
        (true, false) => Proof::Uncut,
    };
    let (outside, on_own_box) = outside(world, &p, name, &chain, own);
    let ahead = ahead.into_iter().map(|(v, first)| (v, proof(first)));
    let outside = outside.into_iter().map(|v| (v, proof(!chain.crosses())));
    let on_own_box = on_own_box.into_iter().filter(|_| cut_behind).map(|v| (v, Proof::OwnBox));
    Ok(elsewhere(&p, ahead.chain(outside).chain(on_own_box).collect(), own))
}

/// The box of the stock of `own`, where that setup has a box of its own: x0, x1, y0, y1, and z0, z1 with a second axis of no meaning.
fn own_box(world: &World, own: Option<&str>, chain: &Chain) -> Option<(Rect, Rect)> {
    let own = Some(own).filter(|s| !chain.crosses() && !crate::setup_stock::uses_carried_stock(world, *s))?;
    crate::stock_sim::stock_box_xy(world, own)?;
    crate::stock_sim::stock_bounds(world, own).map(|(lo, hi)| ([lo.x, hi.x, lo.y, hi.y], [lo.z, hi.z, 0.0, 1.0]))
}

/// For the stamp: can a path that was made before #9402 have a verdict that took two blocks for one? So it is where two places are
/// a rounding step nearer than the block is wide: the one of the setup's own, or one that stands there from an earlier setup (#9445).
/// For a stock that is no box of the setup's own there is no proof, and it can.
pub(super) fn a_step_under_the_width(world: &World, p: &Placing, name: &str, setup: Option<&str>, chain: &Chain) -> bool {
    let Some((block, _)) = own_box(world, crate::setup::effective(world, setup).as_deref(), chain) else { return true };
    let behind = super::BehindClip::of(world, name, setup);
    a_shift_is(world, p, name, chain, |v| a_step_short(v, block, p.rounding.stretch) || behind.a_step_short(v))
}

/// The same for the steps of a grid with two directions along one axis, where the factor of #9402 can be too short (#9871).
pub(super) fn a_grid_step_under_the_width(world: &World, p: &Placing, name: &str, setup: Option<&str>, chain: &Chain) -> bool {
    p.rounding.has_grids()
        && own_box(world, crate::setup::effective(world, setup).as_deref(), chain).is_none_or(|(block, _)| a_shift_is(world, p, name, chain, |v| p.rounding.a_grid_decides(v, block)))
}

/// Is one of the shifts `short` that the readers of `name` ask for: between two of its copies, or to a block of another folder?
fn a_shift_is(world: &World, p: &Placing, name: &str, chain: &Chain, short: impl Fn(V) -> bool) -> bool {
    let own: Vec<V> = std::iter::once([0.0; 3]).chain(p.own.iter().map(|(_, c)| *c)).collect();
    // More copies than that are not read one by one, and what is not read is held. Copy 1 does not count when it is off.
    let read = if p.own.len() - usize::from(p.first_off) > MOST_COPIES { &[] } else { own.as_slice() };
    let ahead = cut_ahead(p, chain, &turns_after(chain), |a| shows(world, a)).into_iter().map(|(v, _)| v);
    let shown = ahead.chain(shown_outside(world, p, name, chain)).map(|v| (v, Proof::Part)).collect();
    elsewhere(p, shown, false).into_iter().any(|(v, _)| short(v))
        || read.iter().enumerate().any(|(i, a)| read[..i].iter().any(|b| short(sub(*a, *b))))
}

/// The places of the other folders that the chain does not have, where `name` is not cut itself, in the frame of `name`: of the
/// operations after it (#9299), in its setup and in each later one that the stock goes on to (#9356), and of the operations in the
/// setups before the chain that this stock comes from (#9431: a chain starts at a setup with its own stock).
/// A block stands from the start of the program, whatever operation shows it. Only the place counts: what a later one cuts is not gone
/// yet. It needs no path: the folder has its places already, and a program is not posted while one of its operations has no path.
///
/// Where the stock is a box of the setup's own, a place on the first block is known and left out here, for each reader and each stamp:
/// so a later folder on one plate makes no operation out of date. Not so where a setup before the chain can have made the part narrower (#9809). For each other stock the reader has the proof. That box can be
/// larger than the block that stands there, so the blocks behind it must agree (#9445).
pub(super) fn shown_outside(world: &World, p: &Placing, name: &str, chain: &Chain) -> Vec<V> {
    if p.no_others() {
        return Vec::new();
    }
    let (mut places, on_own_box) = outside(world, p, name, chain, false);
    if narrowed(world, name, chain) {
        places.extend(on_own_box);
    }
    elsewhere(p, places.into_iter().map(|v| (v, Proof::Part)).collect(), false).into_iter().map(|(v, _)| v).collect()
}

/// No place that the readings of `name` take is higher or lower than the first one, on the box of the setup or not. For a `chain` of one setup.
pub(super) fn all_level(world: &World, name: &str, chain: &Chain) -> bool {
    let p = Placing::of_each(world, name);
    let (places, on_own_box) = outside(world, &p, name, chain, true);
    let ahead = cut_ahead(&p, chain, &turns_after(chain), |_| true).into_iter().map(|(v, _)| v);
    places.into_iter().chain(on_own_box).chain(ahead).all(|v| level(v[2]) == 0.0)
}

/// The places of [`shown_outside`], and the ones that it leaves out because they are on the box of the setup's own. Each one as it is
/// shown, also twice and also where `name` is cut itself. `with_own`: with the copies of `name`, which need the same proof.
fn outside(world: &World, p: &Placing, name: &str, chain: &Chain, with_own: bool) -> (Vec<V>, Vec<V>) {
    let none = (Vec::new(), Vec::new());
    let order = crate::setup::operation_order(world);
    let setup_of = |op: &crate::schema::Operation| crate::setup::effective(world, op.setup.as_deref());
    let Some((at, op)) = order.iter().enumerate().find(|(_, (n, _))| n == name).and_then(|(i, (_, e))| Some((i, crate::model::operation_of(world, e)?))) else {
        return none;
    };
    let own = setup_of(&op);
    let names = crate::setup::names(world);
    let number = |setup: Option<&str>| names.iter().position(|n| Some(n.as_str()) == setup);
    let start = number(crate::setup::effective(world, chain.origin()).as_deref());
    let mut places: Vec<V> = p.own.iter().filter(|_| with_own).map(|(_, c)| *c).collect();
    // The operations of one setup stand together, so its way is asked one time.
    let mut way = (own.clone(), Some(Vec::new()));
    for (i, (n, e)) in order.iter().enumerate().filter(|(i, _)| *i != at) {
        let shifts = p.places_in_others(n);
        let Some(op) = crate::model::operation_of(world, e).filter(|op| !op.suppressed && !shifts.is_empty()) else { continue };
        let (setup, later) = (setup_of(&op), i > at);
        // The chain has the operations ahead from its first setup on.
        if !later && number(setup.as_deref()).zip(start).is_none_or(|(setup, start)| setup >= start) {
            continue;
        }
        if way.0 != setup {
            let (from, to) = if later { (&own, &setup) } else { (&setup, &own) };
            way = (setup.clone(), stays_on(world, from.as_deref(), to.as_deref()));
        }
        if let Some(turns) = &way.1 {
            let here = |v: V| if later { back(turns, v) } else { turned(turns, v) };
            places.extend(shifts.iter().map(|v| if turns.is_empty() { *v } else { here(*v).map(level) }));
        }
    }
    let plate = own_box(world, own.as_deref(), chain);
    // Two boxes that are not one stand at least one box apart along an axis. A turned setup can have its copies along Z of this one, and a
    // pitch can be the height of the block, rounded (#9402).
    let behind = super::BehindClip::of(world, name, own.as_deref());
    let on_the_first = |v: &V| behind.one_block(*v) && plate.is_some_and(|(xy, z)| p.rounding.in_one_block(*v, xy) && in_one_block([v[2], 0.0, 0.0], z, p.rounding.stretch));
    let (on_own_box, places) = places.into_iter().partition(on_the_first);
    (places, on_own_box)
}

/// The turns that the stock takes from setup `from` into the later setup `to`. None where it does not go there: a setup on the way has a
/// new block, or the way is refused.
///
/// The way of the program sim is one step where that gives the same stock ([`crate::stock_sim::route`]). For a setup that is turned back
/// into the hold of `from` that step is a clip, and the stock goes there from setup to setup. So each of the two ways shows the block.
pub(super) fn stays_on(world: &World, from: Option<&str>, to: Option<&str>) -> Option<Vec<CarryTurn>> {
    turns_through(world, from, &crate::stock_sim::route::route(world, from, to)).or_else(|| {
        let names = crate::setup::names(world);
        let at = |setup: Option<&str>| names.iter().position(|n| Some(n.as_str()) == setup);
        let way: Vec<_> = names.get(at(from)? + 1..=at(to)?)?.iter().cloned().map(Some).collect();
        turns_through(world, from, &way)
    })
}

/// The turns into the setups of `way`, from `own` on. None if the stock does not stay on the table in one of them.
fn turns_through(world: &World, own: Option<&str>, way: &[Option<String>]) -> Option<Vec<CarryTurn>> {
    let from = std::iter::once(own).chain(way.iter().map(Option::as_deref));
    let mut turns = Vec::new();
    for (from, to) in from.zip(way) {
        match entry(world, from, to.as_deref()) {
            Ok(Entry::Carry(turn)) => turns.push(turn),
            // Its own stock in the same hold: nothing moves, and what stands past that stock stays. A different machine has a
            // table of its own (#404).
            Ok(Entry::Clip) if one_machine(world, from?, to.as_deref()?).is_ok() => {}
            _ => return None,
        }
    }
    Some(turns)
}

/// A turn leaves float noise where the shift has no part along an axis, and a place on the level of the first one must be on it.
pub(super) fn level(v: f64) -> f64 {
    if near([v, 0.0, 0.0], [0.0; 3]) { 0.0 } else { v }
}

/// Each of `places` one time, less the first one and, without `own`, less the ones where the operation itself is cut.
fn elsewhere(p: &Placing, mut places: Vec<(V, Proof)>, own: bool) -> Vec<(V, Proof)> {
    places.retain(|(v, _)| !near(*v, [0.0; 3]) && (own || !p.own.iter().any(|(_, c)| near(*c, *v))));
    one_each(places)
}

/// Each place one time. Each source at a place shows a block in its own setup, so the strictest of the proofs counts. A place is on the
/// box of the setup's own only if each source is.
fn one_each(mut places: Vec<(V, Proof)>) -> Vec<(V, Proof)> {
    places.sort_by(|(a, _), (b, _)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    places.dedup_by(|a, b| {
        let same = near(a.0, b.0);
        if same {
            b.1 = if a.1 == b.1 { a.1 } else { a.1.min(b.1).max(Proof::Part) };
        }
        same
    });
    places
}

/// The places of [`blocks_of_others_at`] alone.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn places_of_others(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<V>, String> {
    Ok(blocks_of_others_at(world, name, setup)?.into_iter().map(|(v, _)| v).collect())
}

#[cfg(test)]
#[path = "others_tests.rs"]
mod tests;
