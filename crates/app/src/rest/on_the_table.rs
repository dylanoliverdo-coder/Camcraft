//! The part that is really on the table, where a setup declares its own stock in the same hold (#9377).
//!
//! Such a setup starts a chain of its own, and that chain does not have the cuts of the setups before it. But the same part stands on,
//! with each cut. So for the question "is this copy on the first part" the chain goes back through it, to the block that was put there.
//!
//! - It goes from each setup to the one directly before it, and never past one. A new block or another machine ends it.
//! - It does not go to the own block of a setup before the first operation: the program does not start there.
//! - What the setups before left is the proof, as after a carry. It is not the uncut block: a cut can leave parts that are narrower.
//! - The places that the first setup of the chain shows are asked there. In a later one that is turned, they can be above each other.
//! - Only a cut on the list of `rest::cut_reading` is followed. One of a tilted tool or of a T-slot cutter takes all off the part that it
//!   can reach, so it takes no proof away from a place that it is not between. After one that is not on the list there is no proof.
//! - Where each of those cuts stays over the bottom of an upright box, the bottom still has the whole size of the box. Two of them cannot
//!   stand in each other on one level, so there the uncut shape is the proof as before (#9809).
//! - No cut is left out. If the chain does not get back to each setup that cut the part, there is no proof.
//!
//! Provenance: our own document model of the pattern folders (#3012) and of the setups (#320).

use std::collections::HashSet;
use std::hash::Hasher;

use flecs_ecs::prelude::{EntityViewGet, World};

use super::across::{Chain, Segment, chain_of};
use super::ahead::{Ahead, all_ahead};
use super::copies::{V, all_places, back, places, turns_after};
use super::cut_reading::{Reading, by_columns, reading, taken, taken_in_chain};
use super::one_part::OnePart;
use super::others::{Proof, all_level, level, stays_on};
use crate::geometry::Point3;
use crate::stock_sim::{CarryTurn, Cut, cut_of};
use crate::stock_sim::carry::{Entry, entry, one_machine};

/// How much of the bottom must stand under each cut, mm, so that it has the size of the uncut box.
const FLOOR: f64 = 0.1;
/// The radius that a cut left out gives to the step of the columns, mm.
const NO_CUT_R: f64 = 3.0;

/// What a cut that the columns cannot follow takes off the part.
#[derive(Clone, Copy, PartialEq)]
enum Unfollowed {
    /// All that it can reach. Where that is not known, there is no proof.
    Reach,
    /// Nothing: only to say why there is no proof.
    Nothing,
}

/// The parts that prove the places of `name`, each one read when a place asks for it.
pub(crate) struct OnTheTable<'a> {
    world: &'a World,
    name: &'a str,
    setup: Option<&'a str>,
    unfollowed: Unfollowed,
    here: Option<OnePart>,
    /// In the setup that the chain starts in, with the turns from there.
    start: Option<(OnePart, Vec<CarryTurn>)>,
}

impl<'a> OnTheTable<'a> {
    pub(crate) fn of(world: &'a World, name: &'a str, setup: Option<&'a str>) -> Self {
        Self { world, name, setup, unfollowed: Unfollowed::Reach, here: None, start: None }
    }

    /// The place `v` is on the part of the first one. The caller has read the uncut block.
    pub(crate) fn holds(&mut self, v: V, proof: Proof) -> bool {
        let chain = |at_start: bool| chain_into(self.world, self.name, self.setup, (at_start, true));
        let part = |chain: Option<&Chain>| part_of(self.world, chain, self.unfollowed);
        match proof {
            Proof::Uncut => true,
            Proof::OwnBox | Proof::Part => self.here.get_or_insert_with(|| part(chain(false).map(|(c, _)| c).as_ref())).holds(v, || true),
            Proof::Start => {
                let (part, turns) = self.start.get_or_insert_with(|| chain(true).map_or((OnePart::Cut(None), Vec::new()), |(c, turns)| (part(Some(&c)), turns)));
                part.holds(if turns.is_empty() { v } else { back(turns, v).map(level) }, || true)
            }
        }
    }

    /// The operations of earlier setups that the columns cannot follow, if the highest of the blocks at `places` counts for them only. With
    /// it how much lower the top is without them. `height` is that of a block at a place over the first one.
    pub(crate) fn no_proof_for(&mut self, places: &[(V, Proof)], height: impl Fn(V) -> f64) -> Option<(Vec<String>, f64)> {
        let mut without = Self { unfollowed: Unfollowed::Nothing, ..Self::of(self.world, self.name, self.setup) };
        let top = |part: &mut Self| places.iter().filter(|(v, proof)| !part.holds(*v, *proof)).map(|(v, _)| height(*v)).fold(0.0, f64::max);
        let lower = top(self) - top(&mut without);
        if lower <= 0.0 {
            return None;
        }
        let (chain, _) = chain_into(self.world, self.name, self.setup, (false, true))?;
        let mut work = 0;
        let earlier = chain.segments.iter().rev().skip(1).rev().flat_map(|s| &s.ops).filter(|a| !a.suppressed);
        Some((earlier.filter(|a| by_columns(self.world, a, &mut work).is_none()).map(|a| a.name.clone()).collect(), lower))
    }
}

/// The part that stands where `name` starts: for each reader that asks if a copy is on the first one (#9809). In a setup that the chain of
/// `name` has, only a cut that left a proof before does so ([`taken_in_chain`]). In one behind it, where no cut was read, all of the list does.
/// The way back is one more proof, and takes the place of none: the own stock of the chain can be smaller than the block behind it.
pub(super) fn part(world: &World, name: &str, setup: Option<&str>) -> OnePart {
    let Ok(own) = chain_of(world, name, setup, true) else { return OnePart::Cut(None) };
    let part = OnePart::laid(world, &own, |a, work| taken_in_chain(world, a, work));
    if !narrowed(world, name, &own) {
        return part;
    }
    let Some((chain, _)) = chain_into(world, name, setup, (false, true)) else { return OnePart::Cut(None) };
    let in_the_chain = |a: &Ahead| own.segments.iter().any(|s| s.setup == a.setup);
    part.and(OnePart::laid(world, &chain, |a, work| if in_the_chain(a) { taken_in_chain(world, a, work) } else { taken(world, a, work) }))
}

/// [`narrowed`] for the chain of `name`.
pub(crate) fn cuts_behind(world: &World, name: &str, setup: Option<&str>) -> bool {
    chain_of(world, name, setup, false).is_ok_and(|chain| narrowed(world, name, &chain))
}

/// A setup before `chain` cut the part that stays on the table, and it can be narrower than the uncut box: so that box proves nothing.
pub(super) fn narrowed(world: &World, name: &str, chain: &Chain) -> bool {
    let cut = cut_behind(world, chain);
    // A probe cuts nothing.
    let cuts = |op: crate::schema::Operation| !op.suppressed && cut_of(world, &op) != Cut::Nothing && crate::setup::effective(world, op.setup.as_deref()).is_some_and(|s| cut.contains(&s));
    let any = !cut.is_empty() && crate::setup::operation_order(world).iter().filter_map(|(_, e)| crate::model::operation_of(world, e)).any(cuts);
    // Two bottoms on one level cannot stand in each other. One over the other can, where a turned setup has its copies along Z.
    any && !(floor_stands(world, name, chain, &cut) && all_level(world, name, chain))
}

/// Each cut of the setups before `chain` stays over the bottom of the block that was put on the table. That is only read for an upright box
/// that did not move since then.
fn floor_stands(world: &World, name: &str, chain: &Chain, cut: &[String]) -> bool {
    let into = crate::setup::effective(world, chain.origin()).filter(|own| !chain.crosses() && !left_out(world, name, Some(own)));
    let Some(back) = into.and_then(|into| chain_back(world, name, (&into, cut), false)).filter(|c| c.segments.iter().filter_map(|s| s.turn.as_ref()).all(moves_nothing)) else { return false };
    let block = crate::stock_sim::stock_box_xy(world, back.origin()).and_then(|_| crate::stock_sim::stock_bounds(world, back.origin()));
    let earlier = back.segments.iter().rev().skip(1).flat_map(|s| &s.ops).filter(|a| !a.suppressed);
    block.is_some_and(|(bottom, _)| earlier.into_iter().all(|a| stays_over(world, a, bottom.z + FLOOR)))
}

/// A carry in the same hold: each point stays where it is.
fn moves_nothing(turn: &CarryTurn) -> bool {
    [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].iter().all(|p| {
        let q = turn.apply(Point3::new(p[0], p[1], p[2]));
        [q.x, q.y, q.z].iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-9)
    })
}

/// `a` cuts nothing under `floor`: a cutter takes nothing under its tip. A status asks this on each frame, so it reads the stored height
/// only. One with no path cuts nothing yet, and no program is posted with it. Its path moves the stamp if it goes lower.
fn stays_over(world: &World, a: &Ahead, floor: f64) -> bool {
    let op = crate::model::find_by_name(world, &a.name);
    if op.as_ref().and_then(|e| crate::model::operation_of(world, e)).is_some_and(|op| cut_of(world, &op) == Cut::Nothing) {
        return true;
    }
    let deepest = all_places(world, &a.name).iter().map(|v| v[2]).fold(0.0, f64::min);
    let lowest = op.and_then(|e| e.entity_view(world).try_get::<&crate::schema::Toolpath>(crate::schema::Toolpath::lowest_upright));
    reading(world, a) != Reading::None && lowest.is_none_or(|z| z + deepest >= floor)
}

/// For the stamp of a path that the readings at its copies judged: what [`part`] reads and the program ahead does not have. Nothing where
/// that is nothing, so no other stamp moves.
pub(super) fn write(world: &World, name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    let own = chain_of(world, name, setup, false);
    let behind = own.as_ref().is_ok_and(|chain| narrowed(world, name, chain));
    if !behind && own.is_ok_and(|chain| !chain.crosses()) {
        return;
    }
    let chain = chain_into(world, name, setup, (false, false)).map(|(chain, _)| chain);
    let listed = |chain: &Chain| chain.segments.iter().rev().skip(1).flat_map(|s| &s.ops).filter(|a| !a.suppressed).all(|a| reading(world, a) == Reading::Columns);
    if !behind && chain.as_ref().is_some_and(listed) {
        return;
    }
    h.write(b"the-part-on-the-table-9809");
    h.write_u8(u8::from(behind));
    let Some(chain) = chain else { return h.write_u8(0xfe) };
    chain.term(world, h);
    for s in &chain.segments {
        for a in s.ops.iter().filter(|a| !a.suppressed) {
            super::one_part::write_cut(world, a, h);
            super::cut_reading::write(world, a, h);
        }
        h.write_u8(0xfe);
    }
}

/// The cuts of the earlier setups that a carried stock has, which count at a second place too (#9809): the ones that their own folder makes at
/// each of its copies, all on, with a path that is not out of date. A tilted or a turned one is not among them: the columns do not follow it, and one such
/// cut would take the others with it. A turn between ends the way, and so does an own stock.
pub(super) fn made_at_each_copy(world: &World, name: &str, setup: Option<&str>) -> Vec<Ahead> {
    let mut segments = chain_into(world, name, setup, (false, true)).map(|(chain, _)| chain.segments).unwrap_or_default();
    let mut out = Vec::new();
    let upright = |a: &Ahead| crate::stock_sim::first_posed(&a.moves).is_none() && a.moves.iter().all(|m| m.rotary.is_none());
    let mut stays = segments.pop().is_some_and(|s| s.turn.as_ref().is_some_and(moves_nothing));
    while let Some(s) = segments.pop().filter(|_| stays) {
        stays = s.turn.as_ref().is_some_and(moves_nothing);
        out.extend(s.ops.into_iter().filter(|a| a.cut && !a.suppressed && reading(world, a) == Reading::Columns && upright(a) && at_each_copy(world, &a.name)));
    }
    out
}

fn at_each_copy(world: &World, name: &str) -> bool {
    let all = all_places(world, name).len();
    let fresh = |e| crate::operation::status_of(world, &e) == crate::operation::OpStatus::Ok;
    all > 1 && places(world, name).len() == all && crate::model::find_by_name(world, name).is_some_and(fresh)
}

/// The part that `chain` leaves for its last setup.
fn part_of(world: &World, chain: Option<&Chain>, unfollowed: Unfollowed) -> OnePart {
    let Some(chain) = chain else { return OnePart::Cut(None) };
    OnePart::laid(world, chain, |a, work| match unfollowed {
        Unfollowed::Reach => taken(world, a, work),
        // It stays in the chain with no cut: so the part is read, and two uncut blocks are not taken for one part.
        Unfollowed::Nothing => by_columns(world, a, work).or_else(|| Some(vec![Ahead { cut: false, moves: Vec::new(), radius: NO_CUT_R, ..a.clone() }])),
    })
}

/// The moves up to the setup of `name`, or with `at_start` up to the one that its chain starts in, with the turns from there. It goes back
/// through each own stock in the same hold. None where a cut is not known, or where the simulation leaves one out: a jet, a torch or a wire
/// cuts under its tip too, and it can be missing in a chain of carries.
fn chain_into(world: &World, name: &str, setup: Option<&str>, (at_start, with_moves): (bool, bool)) -> Option<(Chain, Vec<CarryTurn>)> {
    if left_out(world, name, setup) {
        return None;
    }
    let mut chain = chain_of(world, name, setup, with_moves).ok()?;
    let turns = turns_after(&chain).into_iter().next().filter(|_| at_start).unwrap_or_default();
    let cut = cut_behind(world, &chain);
    if !cut.is_empty() {
        let into = crate::setup::effective(world, if at_start { chain.origin() } else { setup })?;
        chain = chain_back(world, name, (&into, &cut), with_moves)?;
    } else if at_start {
        return None;
    }
    for s in &mut chain.segments {
        // A probe takes no proof away.
        s.ops.retain(|a| crate::model::find_by_name(world, &a.name).and_then(|e| crate::model::operation_of(world, &e)).is_none_or(|op| cut_of(world, &op) != Cut::Nothing));
    }
    Some((chain, turns))
}

/// An operation of an earlier setup, whose stock stays on the table up to `setup`, has a cut that the simulation leaves out.
fn left_out(world: &World, name: &str, setup: Option<&str>) -> bool {
    let own = crate::setup::effective(world, setup);
    let order = crate::setup::operation_order(world);
    let ahead = order.iter().take_while(|(n, _)| n != name).filter_map(|(_, e)| crate::model::operation_of(world, e));
    ahead.filter(|op| !op.suppressed && cut_of(world, op) == Cut::NotCounted).any(|op| {
        let at = crate::setup::effective(world, op.setup.as_deref());
        at != own && stays_on(world, at.as_deref(), own.as_deref()).is_some()
    })
}

/// The setups before the start of `chain` that have an operation and whose stock stays on the table up to it, in program order.
pub(super) fn cut_behind(world: &World, chain: &Chain) -> Vec<String> {
    let origin = crate::setup::effective(world, chain.origin());
    let cuts: HashSet<_> = crate::setup::operation_order(world)
        .iter()
        .filter_map(|(_, e)| crate::model::operation_of(world, e).filter(|op| !op.suppressed))
        .filter_map(|op| crate::setup::effective(world, op.setup.as_deref()))
        .collect();
    let mut names = crate::setup::names(world);
    names.truncate(names.iter().position(|n| Some(n) == origin.as_ref()).unwrap_or(names.len()));
    names.retain(|n| cuts.contains(n) && stays_on(world, Some(n), origin.as_deref()).is_some());
    names
}

/// The chain of `name` with its moves into the setup `into`, back to the block that was put on the table. `None` where it does not have
/// each of the setups `cut`, or where a carry is refused.
fn chain_back(world: &World, name: &str, (into, cut): (&str, &[String]), with_moves: bool) -> Option<Chain> {
    let mut names = crate::setup::names(world);
    names.truncate(names.iter().position(|n| n == into)? + 1);
    let entered = crate::operation::first_entered(world, name)?;
    let mut ops = all_ahead(world, name, with_moves);
    // From the last setup back.
    let mut segments: Vec<Segment> = Vec::new();
    let mut goes_on = true;
    while let Some(to) = names.pop().filter(|_| goes_on) {
        let turn = match names.last().map(|from| (from, entry(world, Some(from), Some(&to)))) {
            Some((_, Err(_))) => return None,
            Some((_, Ok(Entry::Carry(turn)))) => Some(turn),
            Some((from, Ok(Entry::Clip))) if entered < names.len() && one_machine(world, from, &to).is_ok() => None,
            _ => {
                goes_on = false;
                None
            }
        };
        let setup = Some(to);
        let own = ops.extract_if(.., |a| a.setup == setup).collect();
        segments.push(Segment { setup, turn, ops: own });
    }
    segments.reverse();
    let has = |c: &String| segments.iter().any(|s| s.setup.as_ref() == Some(c));
    cut.iter().all(has).then_some(Chain { segments })
}
