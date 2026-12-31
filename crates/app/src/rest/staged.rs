//! #3035: the rest grid in two halves - the world reads (`stage`) and
//! the stock simulation (`StagedPrior::simulate`), which reads no world
//! and so runs in the generation job, off the session's thread.
//! Provenance: our own design (the #2257 / M5.3 B collect-run seam).

use std::cell::Cell;

use super::across::Chain;
use super::ahead::{Ahead, digest_of};
use super::declared_over::DeclaredOver;
use super::declared_past::DeclaredPast;
use super::stock_state::{self, Kind, Source};
use super::copies::{Credited, credited, shifts};
use super::{PriorPlan, PriorState, carried_grid, prior_digest, simulate_ahead};
use crate::machining2d::GenError;
use crate::stock_sim::carry::{self, Held};
use crate::stock_sim::{Dexel, SimOp, Stock};
use flecs_ecs::prelude::World;

thread_local! {
    static SIMULATIONS: Cell<u64> = const { Cell::new(0) };
}

/// How many same-setup rest grids this thread has simulated - the pin
/// that staging a rest operation simulates none (#3035).
#[must_use]
pub fn prior_simulations() -> u64 {
    SIMULATIONS.with(Cell::get)
}

/// A rest grid whose world reads are done: ready, or the stock and the
/// cached moves ahead, still to be cut.
pub struct StagedPrior {
    ready: Option<PriorState>,
    ahead: Option<(Source, Vec<Ahead>, u64)>,
    copies: Option<(PriorPlan, u64)>,
    keep_grid: bool,
}

impl StagedPrior {
    fn ready(p: PriorState) -> Self {
        Self { ready: Some(p), ahead: None, copies: None, keep_grid: true }
    }

    /// #319: declared material past a carried grid - no mask. The
    /// simulation still runs, so its refusal still refuses.
    #[must_use]
    pub fn without_grid(self) -> Self {
        Self { keep_grid: false, ..self }
    }

    /// Cut the moves ahead into the stock; no world is read here.
    pub fn simulate(self) -> Result<PriorState, GenError> {
        if let Some((plan, digest)) = self.copies {
            SIMULATIONS.with(|n| n.set(n.get().saturating_add(1)));
            let grid = plan.simulate().map_err(|e| GenError::Invalid(format!("rest from previous operations: {e}")))?;
            return Ok(PriorState { grid: self.keep_grid.then_some(grid), digest: Some(digest) });
        }
        let mut state = match (self.ready, self.ahead) {
            (Some(p), _) => p,
            (None, Some((source, ahead, digest))) => {
                SIMULATIONS.with(|n| n.set(n.get().saturating_add(1)));
                let refused = |e: String| GenError::Invalid(format!("rest from previous operations: {e}"));
                let grid = match source {
                    Source::Chain(plan) => plan.simulate(Kind::Left, false).map_err(refused)?,
                    Source::Batch(mut held) => {
                        let runs: Vec<(SimOp, bool)> = ahead
                            .iter()
                            .filter(|a| a.cut)
                            .map(|a| (SimOp { moves: &a.moves, radius: a.radius, ball: a.ball, cone: a.cone, corner: a.corner }, a.drill))
                            .collect();
                        simulate_ahead(&mut held, &runs).map_err(refused)?;
                        held.into_tops().map_err(refused)?
                    }
                };
                PriorState { grid: Some(grid), digest: Some(digest) }
            }
            (None, None) => return Err(GenError::Invalid("internal: a staged rest grid holds nothing".into())),
        };
        if !self.keep_grid {
            state.grid = None;
        }
        Ok(state)
    }
}

/// The rest grid under a declared block that is taller than the carried one
/// (#9073): the block, cut by the operations ahead in the setup itself.
fn declared_grid(world: &World, chain: &Chain, over: &DeclaredOver, min_r: f64) -> Result<Dexel, String> {
    let origin = crate::setup::effective(world, chain.origin());
    let held = Held::Carried(carry::first_carried(world, origin.as_deref(), min_r)?);
    let own = chain.segments.last().map_or(&[][..], |s| &s.ops[..]);
    over.grid(held, chain.segments.iter().filter_map(|s| s.turn.as_ref()), own)
}

/// Same-setup prior stock for the batch arm: keeps no cut records (#8212).
pub(super) fn same_setup_held(world: &World, setup: Option<&str>, min_r: f64) -> Result<Held, String> {
    let mut held = carry::first_held(world, setup, min_r)?;
    if let Held::Plain(Stock::Column(dex)) = &mut held {
        dex.drop_cut_records();
    }
    Ok(held)
}

/// Every world read of [`super::prior_state`], in its order and with its
/// refusals; the same-setup simulation is left to [`StagedPrior::simulate`].
/// A carried chain (#318) stays whole here: its body is cached per thread.
pub fn stage(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> Result<StagedPrior, GenError> {
    let tool_r = super::alone::least_radius(world, name, setup, tool_r);
    let chain = match credited(world, name, setup, false).map_err(GenError::Invalid)? {
        Credited::Whole(chain) => chain,
        // #9212: the stock as each copy of a pattern folder has it.
        Credited::Copies(..) => {
            let plan = super::prior_plan(world, name, setup, tool_r).map_err(|e| GenError::Invalid(format!("rest from previous operations: {e}")))?;
            return Ok(StagedPrior { ready: None, ahead: None, copies: plan.zip(prior_digest(world, name, setup)), keep_grid: true });
        }
    };
    if chain.crosses() {
        // The stock this setup starts from is what the earlier setups
        // left, carried (#318) - a mask even when nothing ahead cut.
        let chain = match credited(world, name, setup, true).map_err(GenError::Invalid)? {
            Credited::Whole(chain) => chain,
            Credited::Copies(..) => return Err(GenError::Invalid("internal: the program ahead changed while it was read".into())),
        };
        let digest = prior_digest(world, name, setup);
        let min_r = chain.ops().filter(|a| a.cut && a.radius > 0.0).map(|a| a.radius).fold(tool_r, f64::min);
        // #9073: a taller declared block is present; the carried body is no mask of it.
        let copies = shifts(world, name);
        let grid = match DeclaredOver::of(world, &chain, setup, &copies) {
            Ok(Some(over)) => declared_grid(world, &chain, &over, min_r),
            // #9139: and so is a block over an empty part of the carried stock.
            Ok(None) => carried_grid(world, &chain, min_r, true).and_then(|left| match DeclaredPast::of(world, &chain, setup, &copies)? {
                Some(past) => past.grid(left, chain.segments.last().map_or(&[][..], |s| &s.ops[..])),
                None => Ok(left),
            }),
            Err(e) => Err(e),
        }
        .map_err(|e| GenError::Invalid(format!("rest from previous setups: {e}")))?;
        return Ok(StagedPrior::ready(PriorState { grid: Some(grid), digest }));
    }
    let mut ahead = chain.into_ops();
    if ahead.is_empty() {
        return Ok(StagedPrior::ready(PriorState { grid: None, digest: None }));
    }
    if !ahead.iter().any(|a| a.cut) {
        // Nothing cut before us: the stock as it came is the rest as
        // it stands, and no mask is a cheaper way to say that (#6551:
        // no digest either, as `prior_digest` says for the stamp).
        return Ok(StagedPrior::ready(PriorState { grid: None, digest: None }));
    }
    let digest = prior_digest(world, name, setup).unwrap_or_else(|| digest_of(&ahead));
    let min_r = ahead.iter().filter(|a| a.cut && a.radius > 0.0).map(|a| a.radius).fold(tool_r, f64::min);
    let refused = |e: String| GenError::Invalid(format!("rest from previous operations: {e}"));
    // #637: the stock on this thread's engine (the column grid by default).
    let source = if let Some(plan) = stock_state::stage_rest(world, setup, min_r, &ahead.iter().collect::<Vec<_>>()).map_err(refused)? {
        Source::Chain(Box::new(plan))
    } else {
        stock_state::load_moves(world, &mut ahead);
        Source::Batch(Box::new(same_setup_held(world, setup, min_r).map_err(refused)?))
    };
    Ok(StagedPrior { ready: None, ahead: Some((source, ahead, digest)), copies: None, keep_grid: true })
}
