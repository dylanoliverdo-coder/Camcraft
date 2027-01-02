//! Re-MACHining: what the previous operations already cut (M3.1 stage D).
//!
//! Provenance: our own design; tool-vs-tool rest roughing is standard
//! practice, specced from general machining knowledge - no vendor
//! implementation inspected. The grid arithmetic is all
//! [`crate::stock_sim`]'s; this module decides only who counts as
//! *before* an operation and what that means for its stamp.
//!
//! ## The laws
//!
//! - **Program order is the post's order - by CALL, not by reference.**
//!   [`crate::setup::operation_order`]: setup rank, then operation position
//!   within a setup - the very function `posting::program_ops` calls.
//!   What the machine will do first IS what was cut first; the sort's
//!   known wart (an operation named `Operation10` sorts before
//!   `Operation2` inside one setup) is shared so re-machining and the
//!   machine can never disagree.
//! - **Rest crosses setups where the body is carried (#318).** A
//!   predecessor in an earlier setup is ahead exactly when the program
//!   sim carries the machined body from its setup into the consumer's
//!   (#317, `across`): the rest grid is then the origin block cut and
//!   carried through every boundary. A setup entered by the clip (same
//!   hold, not linked) starts from its own block - the side that never
//!   assumes material gone; a refused carry refuses the rest by name.
//! - **The mask only removes cuts, never adds them.** The rest state is
//!   the stock grid with every earlier operation's CACHED moves
//!   subtracted; a consumer's level targets are intersected with it, so
//!   a masked run is a subset of the unmasked one. Skipping a column
//!   whose material stands at or below the plane cuts air at worst -
//!   never a gouge. The model's own islands law keeps guarding the
//!   part, mask or no mask.
//! - **The digest reads the path on record, never an intention.** A
//!   predecessor's term is a hash of its CACHED moves, so an edited
//!   but unregenerated operation moves nobody: its parameters changed,
//!   but the path the program would post has not - and that is what
//!   the dependent's rest is computed from. That combination can never
//!   post anyway (`program_ops` refuses any Stale op in the program),
//!   so the dependent is asked to describe the program exactly as it
//!   would ship today. When the earlier op IS regenerated its cache
//!   moves, the dependent's rest digest moves with it, and the
//!   dependent reads Stale: one `RegenerateAll` converges, its rounds
//!   re-reading each predecessor's new path (M3.1 C, #145). (A recorded `stamp` term was the first design; the stamp
//!   digests the parameters, and `EditOperationParams` drops it to
//!   None - an edit would have marked every dependent Stale for a path
//!   that had not moved.)
//! - **Inert data must not staleness-float (AGENTS.md, M1.6).** The
//!   digest is written only when the operation has predecessors and
//!   only into `Pocket3D` stamps: a first operation's stamp is
//!   bit-for-bit what it was before stage D, and an operation type
//!   that reads no mask digests none - a `Face` op is no more affected
//!   by an earlier pocket than it was yesterday.
//! - **Never-generated predecessors cut nothing** and contribute nothing
//!   (#6551: deleting one is no input); once one generates, the digest
//!   moves and the dependent goes Stale - the one-way ratchet the whole
//!   associativity chain runs on.

mod across;
pub(crate) mod ahead;
mod carried_cache;
mod copies;
pub(crate) use copies::{numbered_places, places};
mod alone;
pub(crate) use alone::{as_alone, as_cut, as_posted, leave_ahead, same_as_alone};
mod copy_gap;
pub use copy_gap::{CopyGap, copy_gap};
pub(crate) mod credit;
mod declared_over;
mod declared_past;
mod dive_places;
mod highest;
pub use declared_over::{DeclaredReach, declared_reach};
pub(crate) use declared_past::{Past, carried_solids, declared_gaps, gaps_between, gaps_touched, stands_past};
mod behind_clip;
pub(crate) use behind_clip::BehindClip;
mod others;
pub(crate) use others::{Proof, blocks_of_others_at, blocks_past_the_first, places_of_others};
mod mills; pub(crate) mod pilots; pub mod opened; // #4889: what a V2 hole may count on
mod on_the_table;
pub(crate) use on_the_table::{OnTheTable, cuts_behind};
mod one_part; mod plan; mod plate; mod reach_box; mod cut_reading;
pub(crate) use plan::{SharedCuts, cut_before}; mod sure_cuts; pub(crate) use sure_cuts::less_the_sure_cuts; mod copies_ahead; pub(crate) use copies_ahead::CopiesAhead;
pub(crate) use one_part::{OnePart, write_ahead}; pub(crate) use plate::{pitch_stretch, rounding_of};
mod cuts_there;
pub(crate) use cuts_there::CutsThere;
pub use plan::{posted_plan, prior_plan};
mod sources;
pub use sources::{rest_source_walks, rest_sources};
mod setup_sure;
mod upright_sure;
mod staged;
mod stale;
pub use stale::prior_stale;
#[path = "stock_state/mod.rs"]
mod stock_state;
pub use stock_state::{chain_misses, op_sweeps};
pub(crate) use stock_state::reset as reset_stock_chain;
#[cfg(test)]
pub(crate) use stock_state::tests as stock_chain_test_fixtures;
pub use mills::{mills_ahead, MillAhead, MillsAhead}; pub use pilots::{drills_ahead, turned_ahead, turned_ahead_named, DrillAhead, DrillsAhead, TurnedAhead};
pub use staged::{prior_simulations, stage as stage_prior, StagedPrior};
pub(crate) use across::{standing_from, standing_start};
pub use across::{REST_CARRY_REFUSAL, bounds_in, carried_digest, carried_placed_body, carried_placed_digest, carried_stock_block, carried_stock_body, carried_turns, clipped_digest, crosses_setup, cuts_ahead, entered_body, entered_upright_body, standing_stock, suppressed_cuts_ahead, suppressed_cuts_carried_in};
pub use carried_cache::{CAP as CARRIED_CACHE_CAP, clear as clear_carried_cache, computes as carried_body_computes};
use across::{carried_grid, chain_of};
use ahead::{digest_of, Ahead};
use crate::cl::Move;
use crate::machining2d::GenError;
use crate::stock_sim::carry::Held;
use crate::stock_sim::{self, Dexel, SimOp};
use flecs_ecs::prelude::World;

thread_local! {
    static CARRIED_PRIOR_SWEEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many carried priors this thread has swept from the origin setup's
/// block ([`PriorPlan::simulate`] of a plan that crosses a setup) - the
/// pin that a regenerate with nothing upstream changed sweeps none.
#[must_use]
pub fn carried_prior_sweeps() -> u64 {
    CARRIED_PRIOR_SWEEPS.with(std::cell::Cell::get)
}
/// What the program in front of one operation contributes: the grid it
/// leaves standing (`None` when nothing before it has cut, so no mask
/// is needed) and the digest of everything the mask depends on
/// (`None` when no predecessor has cut - the first-operation case and
/// #6551's uncut ones ahead, whose stamps must not churn).
pub struct PriorState {
    pub grid: Option<Dexel>,
    pub digest: Option<u64>,
}

/// #5680, for the stamp: a 3D Pocket that keeps less stock than an
/// operation that cut ahead of it in the program (any setup, the cheap
/// superset of the generator's chain) - the case whose links the skin law
/// can feed and whose rapids it judges. Reads names and parameters only.
#[must_use]
pub fn thicker_leave_ahead(world: &World, name: &str, params: &crate::operation::OpParams) -> bool {
    let crate::operation::OpParams::Pocket3D { stock_to_leave, .. } = params else {
        return false;
    };
    let own = if stock_to_leave.is_finite() { stock_to_leave.max(0.0) } else { 0.0 };
    ahead::all_ahead(world, name, false)
        .iter()
        .filter(|a| a.cut)
        .any(|a| a.leave > own + crate::verify::LEAVE_TOL)
}


/// The cheap half of the story, for the stamp: `Some(digest)` exactly
/// when this operation has predecessors that cut (or a carry crosses).
/// Reads names, stamps and tool diameters - no grid, no mesh, so
/// `status_of` can ask every frame (M3.1 C's live-questions law).
#[must_use]
pub fn prior_digest(world: &World, name: &str, setup: Option<&str>) -> Option<u64> {
    use std::hash::Hasher;
    let chain = match chain_of(world, name, setup, false) {
        Ok(c) => c,
        // A refused carry digests its reason: generation refuses it by
        // name, and the stamp moves the moment the refusal does.
        Err(e) => {
            let mut h = std::hash::DefaultHasher::new();
            h.write(b"camcraft-rest-refused");
            h.write(e.as_bytes());
            return Some(h.finish());
        }
    };
    let copies = copies::term(world, name, setup, &chain); // #9212
    if !chain.crosses() && copies.is_none() {
        let ahead = chain.into_ops();
        return ahead.iter().any(|a| a.cut).then(|| digest_of(&ahead));
    }
    let mut h = std::hash::DefaultHasher::new();
    if copies.is_some() {
        // The two readings of `rest::alone`: the one of an operation in no folder is all here.
        h.write_u64(as_alone(|| prior_digest(world, name, setup)).unwrap_or_default());
    }
    chain.term(world, &mut h);
    let ahead: Vec<Ahead> = chain.into_ops();
    h.write_u64(digest_of(&ahead));
    copies.into_iter().for_each(|c| h.write_u64(c));
    Some(h.finish())
}

/// The refusal a rest reading of `name` meets (#318): `Some` when the
/// stock its setup starts from has to be carried across a boundary the
/// carry refuses. Generation refuses every op of that setup (#319).
/// #9143: with no step ahead the chain has no such boundary, but the setup
/// still takes its stock across one, so its own refusal is the reason.
#[must_use]
pub fn carry_refusal(world: &World, name: &str, setup: Option<&str>) -> Option<String> {
    chain_of(world, name, setup, false).err().or_else(|| {
        let unknown = crate::setup_stock::uses_carried_stock(world, setup)
            && crate::setup_stock::carried_origin_stock(world, setup).is_none();
        let why = unknown.then(|| crate::setup_stock::carry_refusal_for(world, setup)).flatten()?;
        Some(format!("{REST_CARRY_REFUSAL}: {why}"))
    })
}

/// The grid the previous operations leave standing, and the digest it
/// came from. `tool_r` is the consumer's own radius: the lattice must
/// resolve its passes, and the predecessors' atoms can only make it
/// finer. Refusals are generation errors with the reason named - a
/// program that rest-machines cannot quietly pretend the stock
/// was readable.
pub fn prior_state(
    world: &World,
    name: &str,
    setup: Option<&str>,
    tool_r: f64,
) -> Result<PriorState, GenError> {
    // #3035: the world reads, then the simulation - one thread here;
    // a generation job runs the second half on its worker.
    staged::stage(world, name, setup, tool_r)?.simulate()
}

/// Stage the program ahead for the job thread. Its stock remains lazy
/// until a generator or the verify traverse law reads it.
pub struct PriorPlan {
    source: stock_state::Source,
    /// #9395: the upright operations alone, when one ahead leans.
    upright: Option<Box<stock_state::Plan>>,
    ahead: Vec<Ahead>,
    /// #318: each setup turn and the operations following that turn.
    carried: Vec<(crate::stock_sim::CarryTurn, Vec<Ahead>)>,
    /// Same-setup analytic box XY footprint (`None` otherwise).
    box_xy: Option<(f64, f64, f64, f64)>,
    /// #7236: the top of a box that holds the uncut stock after the turns.
    entry_top: Option<f64>,
    /// #7577: a crossing plan's grid in the world's store, keyed by
    /// everything its sweep reads (`None`: swept fresh every read).
    carried_grid: Option<stock_state::Keyed>,
    /// #9073: the block that the setup declares over the carried one.
    over: Option<declared_over::DeclaredOver>,
    /// #9139: the block that it declares over an empty part of the carried one.
    past: Option<declared_past::DeclaredPast>,
    /// #9212: what each copy of a pattern folder sees beside the operations of this plan, which cut them all.
    copies: Vec<PriorPlan>,
    /// Where the grids of `copies` are kept.
    kept: Vec<stock_state::Keyed>,
    /// The copy stands on the plate of the first place.
    plate: Option<plate::Plate>,
    /// The height that the operations left out of a copy cut the whole block to.
    top: Option<f64>,
    /// This plan, or the one that it is a copy of, has copies.
    in_folder: bool,
    /// #9850 review 6567953595 BLOCKER 2: the plan of the program ahead in
    /// the world frame - the per-place grid of the R plane law, read at
    /// each enabled place's own offset. `None` for an operation in no
    /// folder, for a carried chain, and where the work is too much.
    world: Option<Box<PriorPlan>>,
}

impl PriorPlan {
    /// #5680: the largest stock to leave of the operations ahead that cut
    /// - the skin they may have left on a wall, too thin for the grid.
    #[must_use]
    pub fn leave(&self) -> f64 {
        self.ahead
            .iter()
            .chain(self.carried.iter().flat_map(|(_, ops)| ops.iter()))
            .filter(|a| a.cut)
            .map(|a| a.leave)
            .chain(self.copies.iter().map(Self::leave))
            .chain(self.world.iter().map(|w| w.leave()))
            .fold(0.0, f64::max)
    }

    fn cap_proved_box(&self, dex: &mut Dexel) {
        let Some(box_xy) = self.box_xy.filter(|_| self.carried.is_empty()) else { return };
        let tips = nose_tips(&self.ahead);
        let ops: Vec<SimOp> = atoms(&self.ahead, &tips).into_iter().filter(|(_, d)| !*d).map(|(o, _)| o).collect();
        if let Some(top) = self.top.or_else(|| stock_sim::sure_box_top(&ops, box_xy, dex.stock_z)) { stock_sim::cap_finite_top(dex, top); }
    }

    /// The grid the plan's operations leave standing; a refusal (a
    /// posed predecessor the column grid cannot cut) is the caller's
    /// "prior unknown" - the raw stock, never an acquittal.
    pub fn simulate(&self) -> Result<Dexel, String> {
        self.at_each_copy(highest::Reading::Left)
    }

    fn left(&self) -> Result<Dexel, String> {
        if let stock_state::Source::Chain(plan) = &self.source {
            return plan.simulate(stock_state::Kind::Left, true);
        }
        // #7577: a carried prior is read once per distinct input, not swept
        // from the origin block by every generation that reads it.
        let left = match &self.carried_grid {
            Some(grid) => grid.get_or(|| self.sweep_batch()),
            None => self.sweep_batch(),
        }?;
        // The store holds the carried grid only: no key of it reads the declared block.
        match (&self.past, self.carried.last()) {
            (Some(past), Some((_, own))) => past.grid(left, own),
            _ => Ok(left),
        }
    }

    /// The batch plan swept from its first stock, uncached.
    fn sweep_batch(&self) -> Result<Dexel, String> {
        let mut held = match &self.source {
            stock_state::Source::Chain(plan) => return plan.simulate(stock_state::Kind::Left, true),
            stock_state::Source::Batch(held) => held.as_ref().clone(),
        };
        if let (Some(over), Some((_, own))) = (&self.over, self.carried.last()) {
            return over.grid(held, self.carried.iter().map(|(t, _)| t), own);
        }
        if !self.carried.is_empty() {
            CARRIED_PRIOR_SWEEPS.with(|n| n.set(n.get().saturating_add(1)));
        }
        sweep(&mut held, &self.ahead)?;
        for (turn, ops) in &self.carried {
            held = match held {
                // #9351: laws read this grid, so it covers what a tilt leaves between the columns.
                Held::Carried(c) => Held::Carried(c.carry_read(turn, stock_sim::TiltRead::Covering)?),
                // `prior_plan` builds every crossing plan carried.
                Held::Plain(_) => return Err("a plain prior stock cannot be carried between setups".into()),
            };
            sweep(&mut held, ops)?;
        }
        let mut dex = held.into_tops()?;
        self.cap_proved_box(&mut dex);
        Ok(dex)
    }

    /// #6224: the sure grid bounds the material in every whole cell.
    /// The traverse law reads it, and refuses a carried or non-column grid.
    pub fn simulate_sure(&self) -> Result<Dexel, String> {
        self.at_each_copy(highest::Reading::Sure)
    }

    fn sure(&self) -> Result<Dexel, String> {
        let block = match &self.source {
            stock_state::Source::Chain(plan) => return plan.simulate(stock_state::Kind::Sure, true),
            stock_state::Source::Batch(held) => match held.as_ref() {
                Held::Plain(stock_sim::Stock::Column(block)) => block,
                _ => return Err("only a same-setup column stock has a sure grid".into()),
            },
        };
        if !self.carried.is_empty() {
            return Err("a carried prior stock has no sure grid".into());
        }
        let mut dex = block.clone();
        let tips = nose_tips(&self.ahead);
        let ops: Vec<SimOp> = atoms(&self.ahead, &tips).iter().map(|(op, _)| *op).collect();
        stock_sim::simulate_sure(&mut dex, &ops).map_err(|e| e.to_string())?;
        self.cap_proved_box(&mut dex);
        Ok(dex)
    }
}

/// Cut `ahead` into `held`, each through its own atom.
fn sweep(held: &mut Held, ahead: &[Ahead]) -> Result<(), String> {
    let tips = nose_tips(ahead);
    simulate_ahead(held, &atoms(ahead, &tips))
}

/// A turning insert cuts with its nose: the centre path lowered to the
/// tip, swept as a ball (issue #89). Empty for every other tool.
fn nose_tips(ahead: &[Ahead]) -> Vec<Vec<Move>> {
    let lowered = |a: &Ahead, n: f64| {
        a.moves
            .iter()
            // A vertical-plane arc's centre moves with its ends:
            // lowering only the ends would bend it (review nit).
            .filter(|m| m.arc.as_ref().is_none_or(|a| a.plane.is_xy()))
            .map(|m| {
                let mut m = *m;
                m.from.z -= n;
                m.to.z -= n;
                m
            })
            .collect()
    };
    ahead.iter().map(|a| a.nose.map_or_else(Vec::new, |n| lowered(a, n))).collect()
}

/// Each operation's atom (its nose on `tips`, or its own tool), and
/// whether it is a twist drill.
fn atoms<'a>(ahead: &'a [Ahead], tips: &'a [Vec<Move>]) -> Vec<(SimOp<'a>, bool)> {
    ahead
        .iter()
        .zip(tips)
        .map(|(a, tip)| match a.nose {
            Some(n) => (SimOp { moves: tip, radius: n, ball: true, cone: None, corner: None }, false),
            None => (SimOp { moves: &a.moves, radius: a.radius, ball: a.ball, cone: a.cone, corner: a.corner }, a.drill),
        })
        .collect()
}

/// Run contiguous drill and mill chunks in program order (#2441).
fn simulate_ahead(held: &mut Held, ops: &[(SimOp, bool)]) -> Result<(), String> {
    let mut i = 0;
    while i < ops.len() {
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        let drill = ops[i].1;
        let end = ops[i..].iter().position(|o| o.1 != drill).map_or(ops.len(), |d| i + d);
        let batch: Vec<SimOp> = ops[i..end].iter().map(|o| o.0).collect();
        if drill {
            held.simulate_drill(&batch)?;
        } else {
            held.simulate(&batch)?;
        }
        i = end;
    }
    Ok(())
}
