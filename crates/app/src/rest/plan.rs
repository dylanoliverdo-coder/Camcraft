//! The staging of the program ahead of one operation for verify's prior reading, split out of `rest.rs` for AGENTS.md's
//! 400-line limit (#9212). Provenance: our own design (issues #96, #318, #7577).

use flecs_ecs::prelude::World;

use super::across::{Chain, Segment};
use super::ahead::Ahead;
use super::copies::{Credited, V, credited, shifts};
use super::declared_over::DeclaredOver;
use super::declared_past::DeclaredPast;
use super::plate::Plate;
use super::stock_state::{self, Source};
use super::{PriorPlan, atoms, carried_cache, highest, nose_tips, setup_sure, sources, staged, upright_sure};
use crate::stock_sim::{self, CarryTurn, Dexel, SimOp, carry::Held};

/// The program ahead of `name` in its setup, collected for verify's
/// prior reading: `Ok(None)` when nothing ahead has cut (the raw stock
/// IS the prior), an error when the stock grid cannot be built (the
/// caller treats that as an unknown prior - raw stock).
pub fn prior_plan(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> Result<Option<PriorPlan>, String> {
    let tool_r = super::alone::least_radius(world, name, setup, tool_r);
    let at = &shifts(world, name)[..];
    match credited(world, name, setup, false)? {
        Credited::Whole(chain) => {
            // #7577: the crossing plan's key, over the chain with its paths (the
            // key digests every cutting atom's moves).
            let full = match chain.crosses().then(|| credited(world, name, setup, true)).transpose()? {
                Some(Credited::Whole(full)) => Some(full),
                _ => None,
            };
            plan_of(world, setup, tool_r, (chain, full), at)
        }
        // #9212: what cuts each copy in the same way, and the rest of the program ahead as each of them sees it.
        Credited::Copies(common, seen, world_chain) => {
            // One lattice for all: it resolves each tool ahead.
            let min_r = tool_r;
            let kept = highest::kept(world, setup, min_r, &seen, at);
            let mut copies = Vec::with_capacity(seen.len());
            for (chain, plate) in seen {
                let plan = seen_plan(world, setup, min_r, chain, at)?;
                let box_xy = plan.box_xy.map(|b| plate.as_ref().map_or(b, Plate::bounds));
                let plan = PriorPlan { box_xy, plate, in_folder: true, ..plan };
                // The first place is read as it is in no folder.
                copies.push(if copies.is_empty() { plan } else { plan.proved() });
            }
            // #9850 review 6567953595 BLOCKER 2: the program ahead in the world frame, for the R plane law's
            // per-place read. `None` for a carried chain or where the work is too much; the law then reads no
            // per-place grid, and a copy that stands off refuses.
            let world_plan = world_chain.map(|w| seen_plan(world, setup, min_r, w, at)).transpose()?;
            let bare = Chain { segments: common.segments.iter().map(|s| Segment { setup: s.setup.clone(), turn: s.turn, ops: Vec::new() }).collect() };
            let plan = match plan_of(world, setup, min_r, (common, None), at)? {
                Some(plan) => plan,
                None => seen_plan(world, setup, min_r, bare, at)?,
            };
            Ok(Some(PriorPlan { copies, kept, world: world_plan.map(Box::new), in_folder: true, ..plan }))
        }
    }
}

/// #9847: [`prior_plan`] for a reader that judges the program that posts, and not the path that was planned.
///
/// The rule for the two: a cut that is not in the program clears nothing. [`prior_plan`] keeps the cut of a suppressed
/// operation, because the path was planned with it. That is safe only where the post gate names that cut
/// (`active_program::suppressed_dependencies`), and the gate does not name it for each operation: a tilted one is planned
/// without the cuts of its own setup. So a reader at the post asks here. A deleted, a moved and a not generated operation is
/// not in the chain, which is read from the document as it is now.
///
/// # Errors
/// As [`prior_plan`], and by name for a suppressed operation ahead that has a cut on record.
pub fn posted_plan(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> Result<Option<PriorPlan>, String> {
    if let Some(gone) = super::suppressed_cuts_ahead(world, name, setup).first() {
        return Err(format!("the cut of suppressed {gone} is not in the program"));
    }
    prior_plan(world, name, setup, tool_r)
}

/// The operations ahead in the setup of a path that cut each place of it in the same way (#9212).
pub(crate) struct SharedCuts(Vec<Ahead>);

/// An operation of an earlier setup is in the program ahead: the stock that comes into the setup can be smaller than its uncut
/// shape. `true` where the program ahead is refused.
pub(crate) fn cut_before(world: &World, name: &str, setup: Option<&str>) -> bool {
    super::across::chain_of(world, name, setup, false).map_or(true, |chain| chain.cut_before())
}

impl SharedCuts {
    /// # Errors
    /// A refused carry.
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Result<Self, String> {
        let (Credited::Whole(chain) | Credited::Copies(chain, _, _)) = credited(world, name, setup, true)?;
        Ok(Self(chain.segments.into_iter().next_back().map_or_else(Vec::new, |s| s.ops.into_iter().filter(|a| a.cut).collect())))
    }

    /// `dex` less what they surely cut from it, as [`PriorPlan::simulate_sure`].
    ///
    /// # Errors
    /// A cut that the column grid refuses.
    pub(crate) fn cut(&self, mut dex: Dexel) -> Result<Dexel, String> {
        let tips = nose_tips(&self.0);
        let ops: Vec<SimOp> = atoms(&self.0, &tips).iter().map(|(op, _)| *op).collect();
        stock_sim::simulate_sure(&mut dex, &ops).map_err(|e| e.to_string())?;
        Ok(dex)
    }
}

/// The top of a box that holds the stock which enters the setup (#7236), or of the taller block that it declares (#9073).
fn entry_top(world: &World, origin: Option<&str>, carried: &[(CarryTurn, Vec<Ahead>)], over: Option<&DeclaredOver>) -> Option<f64> {
    setup_sure::carried_top(stock_sim::stock_bounds(world, origin), carried.iter().map(|(t, _)| t)).map(|t| over.map_or(t, |o| t.max(o.top())))
}

/// The block that the setup declares over an empty part of the carried stock (#9139); a taller one has its own rule.
fn past_of(world: &World, chain: &Chain, setup: Option<&str>, over: Option<&DeclaredOver>, at: &[V]) -> Result<Option<DeclaredPast>, String> {
    if over.is_some() { Ok(None) } else { DeclaredPast::of(world, chain, setup, at) }
}

/// The plan of a chain that holds its moves as one copy sees them: never read from the stock chain, which reads the
/// recorded paths.
fn seen_plan(world: &World, setup: Option<&str>, min_r: f64, chain: Chain, at: &[V]) -> Result<PriorPlan, String> {
    let crosses = chain.crosses();
    let origin = crate::setup::effective(world, chain.origin());
    if let Some(why) = sources::turning_refusal(world, setup, chain.ops()) {
        return Err(why);
    }
    let over = DeclaredOver::of(world, &chain, setup, at)?;
    let past = past_of(world, &chain, setup, over.as_ref(), at)?;
    let mut segs = chain.segments.into_iter();
    let ahead = segs.next().map(|s| s.ops).unwrap_or_default();
    let carried: Vec<_> = segs.filter_map(|s| s.turn.map(|t| (t, s.ops))).collect();
    let held = if crosses { Held::Carried(stock_sim::carry::first_carried(world, origin.as_deref(), min_r)?) } else { staged::same_setup_held(world, setup, min_r)? };
    let entry_top = entry_top(world, origin.as_deref(), &carried, over.as_ref());
    let box_xy = (!crosses).then(|| stock_sim::stock_box_xy(world, setup)).flatten();
    Ok(PriorPlan { source: Source::Batch(Box::new(held)), upright: None, ahead, carried, box_xy, entry_top, carried_grid: None, over, past, copies: Vec::new(), kept: Vec::new(), world: None, plate: None, top: None, in_folder: false })
}

/// The plan of one chain, and the same chain with its paths when it crosses a setup.
fn plan_of(world: &World, setup: Option<&str>, tool_r: f64, (chain, full): (Chain, Option<Chain>), at: &[V]) -> Result<Option<PriorPlan>, String> {
    let crosses = chain.crosses();
    let origin = crate::setup::effective(world, chain.origin());
    let over = DeclaredOver::of(world, &chain, setup, at)?;
    let past = past_of(world, &chain, setup, over.as_ref(), at)?;
    let mut segs = chain.segments.into_iter();
    let mut first = segs.next().map(|s| s.ops).unwrap_or_default();
    let nose_ahead = first.iter().any(|a| a.nose.is_some());
    first.retain(|a| a.cut);
    let mut carried: Vec<(crate::stock_sim::CarryTurn, Vec<Ahead>)> = segs
        .filter_map(|s| s.turn.map(|t| (t, s.ops.into_iter().filter(|a| a.cut).collect())))
        .collect();
    let every = || first.iter().chain(carried.iter().flat_map(|(_, o)| o.iter()));
    // A crossing plan is read even when nothing cut: the carried block
    // is not the consumer's own (#318).
    if !crosses && first.is_empty() {
        return Ok(None);
    }
    let ahead: Vec<&Ahead> = every().collect();
    if let Some(why) = sources::turning_refusal(world, setup, ahead.iter().copied()) {
        return Err(why);
    }
    let min_r = ahead.iter().map(|a| a.nose.unwrap_or(a.radius)).filter(|r| *r > 0.0).fold(tool_r, f64::min);
    let box_xy = (!crosses).then(|| stock_sim::stock_box_xy(world, setup)).flatten();
    let mut upright = None;
    let source = if let Some(plan) = (!crosses && !nose_ahead)
        .then(|| stock_state::stage(world, setup, min_r, &ahead)).transpose()?.flatten()
    {
        upright = upright_sure::stage(world, setup, min_r, &ahead)?;
        Source::Chain(Box::new(plan))
    } else {
        stock_state::load_moves(world, &mut first);
        for (_, ops) in &mut carried { stock_state::load_moves(world, ops); }
        let held = if crosses { Held::Carried(stock_sim::carry::first_carried(world, origin.as_deref(), min_r)?) }
            else { staged::same_setup_held(world, setup, min_r)? };
        Source::Batch(Box::new(held))
    };
    let entry_top = entry_top(world, origin.as_deref(), &carried, over.as_ref());
    // #7577: the crossing plan's key, over the chain with its paths (the
    // key digests every cutting atom's moves).
    let carried_grid = full.filter(|_| over.is_none()).and_then(|full| carried_cache::prior_key(world, &full, min_r)).map(|k| stock_state::keyed(world, k));
    Ok(Some(PriorPlan { source, upright, ahead: first, carried, box_xy, entry_top, carried_grid, over, past, copies: Vec::new(), kept: Vec::new(), world: None, plate: None, top: None, in_folder: false }))
}
