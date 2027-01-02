//! What the pattern folders ahead of an operation cut at their other copies (#10179). The plan of the program ahead has each cut at its
//! own place only ([`super::PriorPlan`]), so a wall that copy 2 took away still stands in it. A path that is planned on that stock is on
//! the safe side. A law that holds a post is not: it held a clear program.
//!
//! The order is the one of the post (`posting_pattern::plan`): an operation ahead of a different folder has made all its copies, and so
//! has a member of the same folder in the order "by tool". In the order "by part" it has made the copies up to
//! the one of the reader, and no later one; a member after the reader has made the copies before that one.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::across::chain_of_placed;
use super::ahead::{Ahead, itself};
use super::copies::{MOST_MOVES, Placing, V, declares, moved, near, turns_after};
use super::stock_state::load_moves;
use super::sure_cuts::turned;
use super::{atoms, nose_tips};
use crate::schema::PatternOrder;
use crate::stock_sim::{self, Dexel, SimOp};

/// The cuts at the other copies, in the frame of the operation and as one of its places meets them.
#[derive(Default)]
pub(crate) struct CopiesAhead {
    ops: Vec<Ahead>,
    /// A copy that cuts is not among them: it cannot be read as columns, or there are too many.
    pub(crate) lost: bool,
}

impl CopiesAhead {
    /// Before the operation cuts at the place number `at` of the ones that are on, from 0. Its own cuts at the places before are in it.
    ///
    /// # Errors
    /// A refused carry.
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>, at: usize) -> Result<Self, String> {
        super::as_posted(|| {
            let chain = chain_of_placed(world, name, setup)?;
            let placing = Placing::of_each(world, name);
            let by_tool = crate::pattern_folder::folder_of_member(world, name).is_some_and(|(_, def)| def.order_mode == PatternOrder::ByTool);
            let on: Vec<V> = placing.own.iter().skip(usize::from(placing.first_off)).map(|(_, c)| *c).collect();
            let so_far = |n: usize| on.iter().take(n).copied().collect::<Vec<_>>();
            let turns = turns_after(&chain);
            // A block that the setup declares over the carried stock was not there for the setups before.
            let (declared, last) = (declares(world, &chain).is_some(), chain.segments.len().saturating_sub(1));
            let (mut out, mut work) = (Self::default(), 0_usize);
            if at > 0 {
                // By part, the members after this one have cut the copies before too.
                let later = if by_tool { Vec::new() } else { members_after(world, name, &placing) };
                for a in std::iter::once(name.to_owned()).chain(later).map(|m| itself(world, &m)) {
                    if a.as_ref().is_some_and(|a| a.suppressed) {
                        continue;
                    }
                    let a = a.filter(|a| a.cut);
                    work = work.saturating_add(a.as_ref().map_or(0, |a| a.moves.len().saturating_mul(at)));
                    out.lost |= a.is_none() || work > MOST_MOVES;
                    for c in so_far(if work > MOST_MOVES { 0 } else { at }) {
                        let there = a.as_ref().and_then(|a| moved(a, c)).and_then(|a| turned(a, &[]));
                        out.lost |= there.is_none();
                        out.ops.extend(there);
                    }
                }
            }
            for (i, (s, t)) in chain.segments.into_iter().zip(&turns).enumerate() {
                for mut a in s.ops.into_iter().filter(|a| a.cut && !a.suppressed) {
                    let places: Vec<V> = match placing.with(&a) {
                        true if by_tool => on.clone(),
                        true => so_far(at + 1),
                        false => placing.places(&a),
                    };
                    let mut places = places.into_iter().filter(|c| !near(*c, [0.0; 3])).peekable();
                    if places.peek().is_none() {
                        continue;
                    }
                    load_moves(world, std::slice::from_mut(&mut a));
                    for c in places {
                        work = work.saturating_add(a.moves.len());
                        let there = (work <= MOST_MOVES && !(declared && i < last)).then(|| moved(&a, c).and_then(|a| turned(a, t))).flatten();
                        out.lost |= there.is_none();
                        out.ops.extend(there);
                    }
                }
            }
            Ok(out)
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// `dex` less what they surely cut from it: a field that covers the stock still does.
    ///
    /// # Errors
    /// A cut that the column grid refuses.
    pub(crate) fn surely_cut(&self, mut dex: Dexel) -> Result<Dexel, String> {
        self.with_atoms(false, |ops| stock_sim::simulate_sure(&mut dex, ops).map(|_| ()).map_err(|e| e.to_string()))?;
        Ok(dex)
    }

    /// `dex` less what they cut from it at the centres of its cells. The bore of a drill has no point here, so this takes no less.
    ///
    /// # Errors
    /// A cut that the column grid refuses.
    pub(crate) fn cut(&self, mut dex: Dexel) -> Result<Dexel, String> {
        self.with_atoms(true, |ops| stock_sim::simulate(&mut dex, ops).map_err(|e| e.to_string()))?;
        Ok(dex)
    }

    fn with_atoms(&self, bores: bool, mut cut: impl FnMut(&[SimOp]) -> Result<(), String>) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        let tips = nose_tips(&self.ops);
        let ops: Vec<SimOp> = atoms(&self.ops, &tips).into_iter().map(|(op, drill)| if drill && bores { SimOp { cone: None, ..op } } else { op }).collect();
        cut(&ops)
    }
}

/// The members of the folder that the program cuts after `name`.
fn members_after(world: &World, name: &str, placing: &Placing) -> Vec<String> {
    let order = crate::setup::operation_order(world).into_iter().map(|(n, _)| n);
    order.skip_while(|n| n != name).skip(1).filter(|n| placing.same.contains(n)).collect()
}
