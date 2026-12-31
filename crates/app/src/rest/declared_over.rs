//! #9073: the program ahead in a carried setup that declares a taller block - our own design notes (a grid proves air only from a top at or over the stock that is judged), no vendor material consulted.
//!
//! Such a setup is judged against the declared block
//! (`operation::carried_stock`), and the declared material is present. The
//! carried grid starts at the top of the carried block, so it reads the
//! material over that top as cut away: a holder went through it with no
//! finding. Here the grid starts at the declared top instead, and only the
//! operations ahead in the setup itself cut it. The cuts of the earlier
//! setups were made in the carried block, not in the block declared now, so
//! they give no credit. The grid keeps more stock than there is, never less.
//!
//! The declared block reaching past the carried one in XY is the other half
//! of that law: the lattice does not hold it, and `distrust_prior` answers. A
//! declared block over an empty part of the carried stock is
//! `rest::declared_past` (#9139).

use flecs_ecs::prelude::World;

use super::across::{self, Bounds, Chain};
use super::ahead::Ahead;
use super::copies::V;
use super::{Held, atoms, nose_tips, setup_sure, simulate_ahead};
use crate::stock_sim::{CarryTurn, Dexel, Stock};

/// Containment slack: float noise of a carried corner, never material.
const TOL: f64 = 1e-6;

/// A declared block that stands over the uncut carried one.
pub(super) struct DeclaredOver {
    declared: Bounds,
    /// The uncut carried block, in the consumer's frame.
    block: Bounds,
    /// The other places of the path (#9212).
    copies: Vec<V>,
}

impl DeclaredOver {
    /// The case of the consumer `setup` of `chain`; `None` when the chain
    /// crosses no setup, when the setup declares no block, or when that block
    /// is not taller than the carried one.
    ///
    /// # Errors
    /// An origin setup with no stock to carry.
    pub(super) fn of(world: &World, chain: &Chain, setup: Option<&str>, copies: &[V]) -> Result<Option<Self>, String> {
        if !chain.crosses() || !crate::setup_stock::has_declared_stock(world, setup) {
            return Ok(None);
        }
        let Some(declared) = crate::model::stock_world_aabb_for(world, setup).map(|b| (b.min, b.max)) else {
            return Ok(None);
        };
        let block = across::carried_block(world, chain)?;
        Ok(block.filter(|b| declared.1.z > b.1.z + TOL).map(|block| Self { declared, block, copies: copies.to_vec() }))
    }

    /// The top of the declared block.
    pub(super) fn top(&self) -> f64 {
        self.declared.1.z
    }

    /// The declared block on the lattice of `held` after `turns`, cut by
    /// those of `own`, the operations ahead in the consumer's setup, that cut. A column
    /// beside the declared block stands to the uncut carried top.
    ///
    /// # Errors
    /// A turn the lattice cannot hold, or a cut the column grid refuses.
    pub(super) fn grid<'a>(&self, held: Held, turns: impl Iterator<Item = &'a CarryTurn>, own: &[Ahead]) -> Result<Dexel, String> {
        let mut dex = setup_sure::box_on_lattice(held, turns, self.top())?;
        let half = dex.cell * 0.5;
        for iy in 0..dex.ny {
            for ix in 0..dex.nx {
                let c = dex.center(ix, iy);
                let at = |(lo, hi): Bounds, s: V| {
                    let (x, y) = (c.x + s[0], c.y + s[1]);
                    x + half > lo.x + TOL && x - half < hi.x - TOL && y + half > lo.y + TOL && y - half < hi.y - TOL
                };
                let meets = |b: Bounds| at(b, [0.0; 3]) || self.copies.iter().any(|s| at(b, *s));
                if !meets(self.declared) {
                    let top = if meets(self.block) { self.block.1.z } else { f64::NEG_INFINITY };
                    dex.set(ix + iy * dex.nx, top);
                }
            }
        }
        // The section of a laid bar reads a column beside the bar as air (#9139).
        let tops: Vec<f64> = dex.tops().collect();
        cut_by(dex.with_tops(&tops), own)
    }
}

/// `dex` cut by those of `own` that cut. An operation that surely removed
/// nothing (a probe, an undercut head) has no atom: its radius is 0, and the
/// sweep refuses that.
pub(super) fn cut_by(dex: Dexel, own: &[Ahead]) -> Result<Dexel, String> {
    let mut held = Held::Plain(Stock::Column(dex));
    let tips = nose_tips(own);
    let ops: Vec<_> = own.iter().zip(atoms(own, &tips)).filter(|(a, _)| a.cut).map(|(_, op)| op).collect();
    simulate_ahead(&mut held, &ops)?;
    held.into_tops()
}

/// How the declared block of a setup can have material that the carried stock
/// does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredReach {
    /// It is taller than the carried block (#9073).
    Over,
    /// It is not taller, but the carried stock can leave a part of its own
    /// bounds empty (#9139), or the block goes under it (#9199).
    Gaps,
}

/// For the stamp: the reach of the block that the setup of `name` declares over
/// the stock that is carried into it. A carry that refuses reads `None`: the
/// stamp digests the refusal itself ([`super::prior_digest`]).
#[must_use]
pub fn declared_reach(world: &World, name: &str, setup: Option<&str>) -> Option<DeclaredReach> {
    // The cheap reads first: the stamp asks on every status read.
    if !(crate::setup_stock::uses_carried_stock(world, setup) && crate::setup_stock::has_declared_stock(world, setup)) {
        return None;
    }
    let chain = across::chain_of(world, name, setup, false).ok()?;
    match DeclaredOver::of(world, &chain, setup, &[]) {
        Ok(Some(_)) => Some(DeclaredReach::Over),
        Ok(None) => super::declared_past::can_leave_gaps(world, &chain, setup).then_some(DeclaredReach::Gaps),
        Err(_) => None,
    }
}
