//! What the operations ahead in a setup cut where one copy of a pattern folder is (#9281).
//!
//! The grid of the program ahead covers the block of the first place. Over that block or beside it a copy meets stock which that
//! grid does not have, and there each cut counts where the program makes it: an operation of the same folder at this copy, one
//! of another folder at each of its copies, and each other one at its own place.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::across::chain_of;
use super::ahead::Ahead;
use super::copies::{MOST_MOVES, Placing, V, moved, near, reach, sub};
use super::on_the_table::made_at_each_copy;
use super::{atoms, nose_tips};
use crate::stock_sim::{self, Dexel, SimOp};

pub(crate) struct CutsThere {
    ops: Vec<Ahead>,
    /// Those of the earlier setups that count at their copies ([`super::on_the_table::made_at_each_copy`]).
    before: Vec<Ahead>,
    placing: Placing,
}

impl CutsThere {
    /// # Errors
    /// A refused carry.
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Result<Self, String> {
        let own = chain_of(world, name, setup, true)?.segments.pop();
        let ops = own.map_or_else(Vec::new, |s| s.ops.into_iter().filter(|a| a.cut).collect());
        Ok(Self { ops, before: made_at_each_copy(world, name, setup), placing: Placing::of_each(world, name) })
    }

    /// Where the program cuts `a`, as the copy at `at` sees it.
    fn places(&self, a: &Ahead, at: V) -> Vec<V> {
        if self.placing.with(a) { vec![[0.0; 3]] } else { self.placing.places(a).into_iter().map(|s| sub(s, at)).collect() }
    }

    /// `dex`, in the frame of the path, less what is surely cut from it before the copy at `at`. A cut that cannot be read, or
    /// too many of them, count as not there.
    pub(crate) fn cut(&self, at: V, dex: Dexel) -> Dexel {
        self.cut_by(self.ops.iter().map(|a| (a, self.places(a, at))), dex)
    }

    /// The same for the uncut block at `block` alone, which a carried stock starts from (#9809). There a cut of an earlier setup counts too, where its own folder made it at that
    /// same place.
    pub(crate) fn cut_block(&self, at: V, block: V, dex: Dexel) -> Dexel {
        let there = |a: &Ahead| if self.placing.places(a).iter().any(|p| near(*p, block)) { vec![sub(block, at)] } else { Vec::new() };
        self.cut_by(self.before.iter().map(|a| (a, there(a))).chain(self.ops.iter().map(|a| (a, self.places(a, at)))), dex)
    }

    fn cut_by<'a>(&self, ops: impl Iterator<Item = (&'a Ahead, Vec<V>)>, dex: Dexel) -> Dexel {
        if dex.nx == 0 || dex.ny == 0 {
            return dex;
        }
        let (lo, hi) = (dex.center(0, 0), dex.center(dex.nx - 1, dex.ny - 1));
        let (mut here, mut moves) = (Vec::new(), 0usize);
        for (a, places) in ops {
            let Some(r) = reach(a, &[]) else { continue };
            for v in places {
                if r[0] + v[0] > hi.x + dex.cell || r[1] + v[0] < lo.x - dex.cell || r[2] + v[1] > hi.y + dex.cell || r[3] + v[1] < lo.y - dex.cell {
                    continue;
                }
                moves = moves.saturating_add(a.moves.len());
                if moves > MOST_MOVES {
                    return dex;
                }
                here.extend(moved(a, v));
            }
        }
        let tips = nose_tips(&here);
        let ops: Vec<SimOp> = atoms(&here, &tips).iter().map(|(op, _)| *op).collect();
        let mut out = dex.clone();
        match stock_sim::simulate_sure(&mut out, &ops) {
            Ok(_) => out,
            Err(_) => dex,
        }
    }
}
