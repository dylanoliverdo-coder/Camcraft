//! Where the part that a setup takes over was cut first (#10010).
//!
//! A carry starts in the setup before it that has a stock of its own. In the same hold that setup does not
//! move the part: the simulation clips the stock to its block, or steps over it, and the cuts of the setups
//! before stay in it (#320, #8770). So the program ahead starts before that setup.
//!
//! The way is the one of the simulation: the setups with a cut that it counts, and between two of them the
//! setups that [`route::route`] says. [`carry::entry`] says how the stock enters each one. Back from the
//! setup that takes the part over, the cuts end
//!
//! - at a new block: an own stock in another hold;
//! - at an own stock that somebody **picked**: another part lies there, also in the same hold (#9854). Not where
//!   that setup is on another machine than the next cut: its part is not in this vise;
//! - at a clip into a setup that cuts on a machine where no setup before it cut: no cut goes with the part to
//!   another machine (#404);
//! - at `origin` itself, where no setup before it cut on that machine, for the same reason.
//!
//! A step that the simulation refuses is no such end, and an empty setup on another machine is none.
//! Back on a machine that cut before is none too, because the same part can still be there. The simulation
//! then says why, and the stock is not known.
//!
//! Provenance: our own design.

use flecs_ecs::prelude::{Entity, World};

use super::{ahead, taken};
use crate::active_program::OpList;
use crate::operation::{self, OpStatus};
use crate::setup_stock::{self, StockSource};
use crate::stock_sim::carry::{self, Entry};
use crate::stock_sim::{self, Body, Cut, Planned, TiltRead, cut_of, route};
use crate::{model, program_entry, setup};

/// Does this operation cut, also where the simulation leaves that out?
pub(super) fn cuts(world: &World, op: &Entity) -> bool {
    model::operation_of(world, op).is_none_or(|op| cut_of(world, &op) != Cut::Nothing)
}

/// The setups with a cut that the simulation counts, in program order.
pub(super) fn cut_in(world: &World) -> Vec<String> {
    let off = crate::pattern_folder::off_their_place(world, None);
    let counted = |n: &str, e: &Entity| !off.contains(n) && model::operation_of(world, e).is_some_and(|op| cut_of(world, &op) == Cut::Counted);
    let mut all: Vec<String> = Vec::new();
    for (n, e) in crate::active_program::active(world) {
        if counted(&n, &e) && let Some(s) = program_entry::effective_setup(world, &e).filter(|s| all.last() != Some(s)) {
            all.push(s);
        }
    }
    all
}

/// Does `at` cut on a machine where no setup before it cut? Then another part lies there. Back on a machine
/// that cut before, the part can still be in its vise, and nobody knows.
fn first_on_its_machine(world: &World, cuts: &[String], at: &str) -> bool {
    let before = cuts.iter().take_while(|c| *c != at);
    cuts.iter().any(|c| c == at) && before.clone().next().is_some() && before.clone().all(|c| carry::one_machine(world, c, at).is_err())
}

/// Where the cuts in a stock start.
pub(crate) struct Start {
    pub(super) setup: String,
    /// The block of `setup` is what the stock is made of, also when its first cut is in a later setup.
    pub(crate) whole: bool,
    /// Somebody picked that block. The simulation can go past it (#9854), so its body is another one then.
    pub(crate) picked: bool,
}

/// The setup whose cuts are the first ones in the stock that `name` takes over from `origin`, where the carry
/// starts. `cuts`: [`cut_in`].
///
/// From `origin` on the part is carried, so only the way into the next cut after it, and the ways before that,
/// can have a start. They are read from there back.
pub(super) fn from(world: &World, cuts: &[String], origin: &str, name: &str) -> Start {
    let names = setup::names(world);
    let rank = |s: &str| setup::rank(&names, Some(s));
    let own = |s: &str| setup_stock::stored(world, s) == Some(StockSource::Own);
    let cuts: Vec<String> = cuts.iter().filter(|s| rank(s) < rank(name)).cloned().collect();
    let before: Vec<&str> = cuts.iter().map(String::as_str).filter(|s| rank(s) < rank(origin)).collect();
    let here = |s: &str| carry::one_machine(world, s, origin).is_ok();
    if !before.is_empty() && !before.iter().any(|s| here(s)) && !names.iter().take(rank(origin)).any(|s| own(s) && here(s)) {
        // The machine of this vise cut nothing before, and nobody picked a block there: the own one of `origin` lies in
        // it (#404).
        return Start { setup: origin.to_owned(), whole: true, picked: own(origin) };
    }
    let mut to = cuts.iter().map(String::as_str).find(|s| rank(s) >= rank(origin)).unwrap_or(name);
    for last in before.iter().rev() {
        let way: Vec<String> = std::iter::once(Some((*last).to_owned())).chain(route::route(world, Some(last), Some(to))).flatten().collect();
        for step in way.windows(2).rev() {
            let (before, at) = (step[0].as_str(), step[1].as_str());
            // The simulation steps over an empty setup with the same block, picked or not. One on another machine than
            // `at` has its part in the vise of that machine.
            let lies_here = |s: &&String| own(s) && carry::one_machine(world, s, at).is_ok();
            if let Some(picked) = names.get(rank(before) + 1..=rank(at)).and_then(|passed| passed.iter().rfind(lies_here)) {
                return Start { setup: picked.clone(), whole: true, picked: true };
            }
            let ends = match carry::entry(world, Some(before), Some(at)) {
                Ok(Entry::NewBlock) => true,
                Ok(Entry::Clip) => first_on_its_machine(world, &cuts, at),
                Ok(Entry::Carry(_)) | Err(_) => false,
            };
            if ends {
                return Start { setup: at.to_owned(), whole: true, picked: false };
            }
        }
        to = last;
    }
    // The first cut is in the block of `origin` or before it.
    Start { setup: before.first().copied().unwrap_or(origin).to_owned(), whole: false, picked: false }
}

/// [`from`] for the stock that `name` takes over. `None` where it takes none, or where the carry is refused.
pub(super) fn of(world: &World, name: &str) -> Option<Start> {
    setup_stock::carried_origin_stock(world, Some(name)).map(|(origin, _, _)| from(world, &cut_in(world), &origin, name))
}

impl Start {
    /// Why the simulation does not bring the stock from here into `to`, over the setups of `cuts` between them. It is
    /// the walk of the simulation without its cuts, so it costs no body.
    pub(super) fn refusal(&self, world: &World, cuts: &[String], to: &str) -> Option<String> {
        let names = setup::names(world);
        let rank = |s: &str| setup::rank(&names, Some(s));
        let mut frame = self.setup.clone();
        for stop in cuts.iter().map(String::as_str).filter(|c| rank(c) > rank(&self.setup) && rank(c) < rank(to)).chain([to]) {
            for at in route::route(world, Some(&frame), Some(stop)).into_iter().flatten() {
                let step = match carry::entry(world, Some(&frame), Some(&at)) {
                    Ok(Entry::Clip) => carry::one_machine(world, &frame, &at).err().or_else(|| stock_sim::clip_refusal(world, Some(&at))),
                    Ok(Entry::Carry(_) | Entry::NewBlock) => None,
                    Err(why) => Some(why),
                };
                if step.is_some() {
                    return step;
                }
                frame = at;
            }
        }
        None
    }

    /// The body that `planned` leaves for `name`, by the walk of the simulation. With no cut it is the block of
    /// `setup`, as the setups after it clip it. `finest`: a radius that the
    /// grid resolves beside the cutters, or infinity.
    ///
    /// # Errors
    /// Each refusal of the simulation.
    pub(super) fn bring(&self, world: &World, planned: &[Planned], name: &str, finest: f64) -> Result<Body, String> {
        stock_sim::refuse_unjudged(planned)?;
        // A block with no cut in it is still the block (#8911): the walk starts there, and not in the first
        // setup that cuts.
        let to = planned.first().and_then(|p| setup::effective(world, p.setup.as_deref())).unwrap_or_else(|| name.to_owned());
        let lead = if self.whole && to != self.setup {
            let way = route::route(world, Some(&self.setup), Some(&to));
            std::iter::once(Some(self.setup.clone())).chain(way).collect()
        } else {
            Vec::new()
        };
        let w = carry::walk(world, planned, lead, (Some(name), TiltRead::Exact), false, finest)?;
        w.held.into_carried(world, w.origin.as_deref())?.into_body()
    }
}

/// Does setup `name` start from a stock that no operation of the program cut? A probe cuts nothing.
#[must_use]
pub fn untouched(world: &World, name: &str) -> bool {
    let declared = (!name.is_empty()).then_some(name);
    let Some((name, _)) = taken(world, declared) else { return true };
    let first = of(world, &name).map(|s| s.setup);
    !ahead(world, first.as_deref(), &name).iter().any(|(_, e)| cuts(world, e))
}

pub(super) fn first_open(world: &World, ops: &OpList) -> Option<String> {
    ops.iter().find(|(_, e)| operation::status_of(world, e) != OpStatus::Ok).map(|(n, _)| n.clone())
}

/// The operation ahead with no current toolpath that the stock of `name`
/// waits for. The post holds that operation itself, and names it.
#[must_use]
pub fn waits(world: &World, name: &str) -> Option<String> {
    first_open(world, &ahead(world, of(world, name).map(|s| s.setup).as_deref(), name))
}

/// The same from the first setup on: such an operation can be before a picked block, and the simulation has no body
/// for `name` then.
pub(crate) fn waits_from_the_start(world: &World, name: &str) -> Option<String> {
    first_open(world, &ahead(world, None, name))
}
