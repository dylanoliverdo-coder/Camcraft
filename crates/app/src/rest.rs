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
//! - **Never-generated predecessors cut nothing** and contribute only
//!   their marker; the moment one generates, the dependent's digest
//!   moves and it goes Stale - the same one-way ratchet the whole
//!   associativity chain runs on.

mod across;
mod ahead;
mod carried_cache;
mod pilots;
mod staged;
mod resolution;

// Only the carried planning grid, never the cutter or the verifier.
// The same term in prior_digest invalidates old masks on reopen.
fn layer_hint(world: &World, name: &str, min_radius: f64) -> f64 {
    let Some(entity) = crate::model::find_by_name(world, name) else { return min_radius };
    let Some(op) = crate::model::operation_of(world, &entity) else { return min_radius };
    if let crate::operation::OpParams::Pocket3D { stepdown, stock_to_leave, .. } = &op.params {
        resolution::grid_hint(min_radius, *stepdown, *stock_to_leave)
    } else {
        min_radius
    }
}

pub use pilots::{drills_ahead, turned_ahead, DrillAhead, TurnedAhead};
pub use staged::{prior_simulations, stage as stage_prior, StagedPrior};

pub use across::{REST_CARRY_REFUSAL, carried_digest, carried_stock_block, carried_stock_body, entered_body};
pub use carried_cache::{CAP as CARRIED_CACHE_CAP, clear as clear_carried_cache, computes as carried_body_computes};
use across::{carried_grid, chain_of};
use ahead::{ahead_of, digest_of, Ahead};
use crate::cl::Move;
use crate::machining2d::GenError;
use crate::stock_sim::carry::Held;
use crate::stock_sim::{self, Dexel, SimOp};
use flecs_ecs::prelude::World;

/// What the program in front of one operation contributes: the grid it
/// leaves standing (`None` when nothing before it has cut, so no mask
/// is needed) and the digest of everything the mask depends on
/// (`None` when there are no predecessors at all - the first-operation
/// case, whose stamp must not churn).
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
/// when this operation has predecessors whose work it may consume.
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
    if !chain.crosses() {
        let ahead = chain.into_ops();
        return (!ahead.is_empty()).then(|| digest_of(&ahead));
    }
    let mut h = std::hash::DefaultHasher::new();
    chain.term(world, &mut h);
    let hint = layer_hint(world, name, f64::MAX);
    if hint < f64::MAX {
        h.write(b"carried-rest-layer-v1");
        h.write(&hint.to_bits().to_le_bytes());
    }
    let ahead: Vec<Ahead> = chain.into_ops();
    h.write_u64(digest_of(&ahead));
    Some(h.finish())
}

/// The refusal a rest reading of `name` meets (#318): `Some` when the
/// stock its setup starts from has to be carried across a boundary the
/// carry refuses. Generation refuses every op of that setup (#319).
#[must_use]
pub fn carry_refusal(world: &World, name: &str, setup: Option<&str>) -> Option<String> {
    chain_of(world, name, setup, false).err()
}

/// The suppressed operations (#110) ahead of `name` in its setup that
/// cut something: the program `name` was generated against holds their
/// cut (this walk has no suppressed filter - by design, the mask is
/// what WAS planned), so posting `name` without them would rapid and
/// slot into stock nothing judged. Never-cutting ones (never
/// generated, an empty path, a probe) are not named: they removed no
/// material `name` could have assumed gone.
#[must_use]
pub fn suppressed_cuts_ahead(world: &World, name: &str, setup: Option<&str>) -> Vec<String> {
    // Across every carried setup boundary too (#318); a refused carry
    // refuses generation, so the same-setup walk is what stands then.
    chain_of(world, name, setup, false)
        .map(across::Chain::into_ops)
        .unwrap_or_else(|_| ahead_of(world, name, setup, false))
        .into_iter()
        .filter(|a| a.cut)
        .filter(|a| {
            crate::model::find_by_name(world, &a.name)
                .and_then(|e| crate::model::operation_of(world, &e))
                .is_some_and(|op| op.suppressed)
        })
        .map(|a| a.name)
        .collect()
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

/// The program ahead of one operation, collected but not yet cut
/// (issue #96 review): the stock grid and the predecessors' cached
/// moves with their atoms. Verify's vertical-rapid law needs the rest
/// surface only when it has convicted a dive, so the simulation - the
/// costly half of [`prior_state`] - runs on the job thread, and only
/// then ([`PriorPlan::simulate`]).
pub struct PriorPlan {
    /// #637: the stock on the engine the plan was built with - plain for
    /// a same-setup plan, two-sided carried stock for a crossing one.
    held: Held,
    ahead: Vec<Ahead>,
    /// #318: the setups the body is carried through after `ahead` is
    /// cut - each turn and the cut operations of that setup. Empty for a
    /// same-setup plan.
    carried: Vec<(crate::stock_sim::CarryTurn, Vec<Ahead>)>,
    /// Original analytic box XY footprint before any turn (`None` otherwise).
    box_xy: Option<(f64, f64, f64, f64)>,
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
            .fold(0.0, f64::max)
    }

    fn cap_proved_box(&self, dex: &mut Dexel) {
        let Some(box_xy) = self.box_xy.filter(|_| self.carried.is_empty()) else { return };
        let tips = nose_tips(&self.ahead);
        let ops: Vec<SimOp> = atoms(&self.ahead, &tips).into_iter().filter(|(_, d)| !*d).map(|(o, _)| o).collect();
        if let Some(top) = stock_sim::sure_box_top(&ops, box_xy, dex.stock_z) { stock_sim::cap_finite_top(dex, top); }
    }

    /// The grid the plan's operations leave standing; a refusal (a
    /// posed predecessor the column grid cannot cut) is the caller's
    /// "prior unknown" - the raw stock, never an acquittal.
    pub fn simulate(&self) -> Result<Dexel, String> {
        let mut held = self.held.clone();
        sweep(&mut held, &self.ahead)?;
        for (turn, ops) in &self.carried {
            held = match held {
                Held::Carried(c) => Held::Carried(c.carry_through(turn)?),
                // `prior_plan` builds every crossing plan carried.
                Held::Plain(_) => return Err("a plain prior stock cannot be carried between setups".into()),
            };
            sweep(&mut held, ops)?;
        }
        let mut dex = held.into_tops()?;
        self.cap_proved_box(&mut dex);
        Ok(dex)
    }

    /// A feed plunge after indexing can still use cuts made in its own
    /// setup. Start with the entire original analytic block, transformed
    /// through the same turns. No turned grid sample proves removal.
    /// Earlier frames can only remove metal, so filling them back in is
    /// conservative. A missing bound leaves the original warning in place.
    pub(crate) fn indexed_plunge_grid(&self) -> Option<Dexel> {
        use crate::geometry::Point3;
        use crate::operation::OpType;
        let Held::Carried(stock_sim::CarriedStock::Column(raw)) = &self.held else {
            return None;
        };
        let (_, here) = self.carried.last()?;
        let (x0, x1, y0, y1) = self.box_xy?;
        let (bottom, top) = (raw.floor_at(0), raw.dex.stock_z);
        if !(bottom.is_finite() && top.is_finite() && bottom < top) {
            return None;
        }
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for x in [x0, x1] {
            for y in [y0, y1] {
                for z in [bottom, top] {
                    let p = self.carried.iter().fold(Point3::new(x, y, z), |p, (turn, _)| turn.apply(p));
                    if !p.is_finite() {
                        return None;
                    }
                    for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                        lo[i] = lo[i].min(v);
                        hi[i] = hi[i].max(v);
                    }
                }
            }
        }
        // cells_across snaps near-integral extents. Keep the final
        // cell even for a transformed edge just past the grid line.
        let step = raw.dex.cell;
        let mut dex = Dexel::block(lo[0], lo[1], hi[0] + step, hi[1] + step, hi[2], step).ok()?;
        // Restrict this extra proof to upright milling sweeps. In
        // particular no point drill is credited as a flat cylinder.
        let ops: Vec<_> = here.iter()
            .filter(|a| matches!(a.kind, OpType::Face | OpType::Contour | OpType::Pocket3D)
                && !a.drill && a.nose.is_none() && a.cone.is_none())
            .map(|a| SimOp { moves: &a.moves, radius: a.radius, ball: a.ball, cone: None, corner: a.corner })
            .collect();
        if ops.is_empty() {
            return None;
        }
        stock_sim::simulate_sure(&mut dex, &ops).ok()?;
        let bounds = (lo[0], hi[0], lo[1], hi[1]);
        if let Some(z) = stock_sim::sure_box_top(&ops, bounds, hi[2]) {
            stock_sim::cap_finite_top(&mut dex, z);
        }
        Some(dex)
    }

    /// #6224: the grid the plan's operations SURELY cut, each column an
    /// upper bound of its whole cell ([`stock_sim::simulate_sure`]) - what
    /// Verify's traverse law reads. Only a same-setup plan on the column
    /// engine has one: a carried body read on a turned lattice bounds
    /// nothing between its centres, so it is refused (the raw stock).
    pub fn simulate_sure(&self) -> Result<Dexel, String> {
        let Held::Plain(stock_sim::Stock::Column(block)) = &self.held else {
            return Err("only a same-setup column stock has a sure grid".into());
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

/// The program ahead of `name` in its setup, collected for verify's
/// prior reading: `Ok(None)` when nothing ahead has cut (the raw stock
/// IS the prior), an error when the stock grid cannot be built (the
/// caller treats that as an unknown prior - raw stock).
pub fn prior_plan(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> Result<Option<PriorPlan>, String> {
    let chain = chain_of(world, name, setup, true)?;
    let crosses = chain.crosses();
    let origin = crate::setup::effective(world, chain.origin());
    let mut segs = chain.segments.into_iter();
    let first: Vec<Ahead> = segs.next().map(|s| s.ops).unwrap_or_default().into_iter().filter(|a| a.cut).collect();
    let carried: Vec<(crate::stock_sim::CarryTurn, Vec<Ahead>)> = segs
        .filter_map(|s| s.turn.map(|t| (t, s.ops.into_iter().filter(|a| a.cut).collect())))
        .collect();
    let every = || first.iter().chain(carried.iter().flat_map(|(_, o)| o.iter()));
    // A crossing plan is read even when nothing cut: the carried block
    // is not the consumer's own (#318).
    if !crosses && first.is_empty() {
        return Ok(None);
    }
    let ahead: Vec<&Ahead> = every().collect();
    // #89 review (B1/B2): on a lathe the column grid credits a turning
    // move under standing material (a parting kerf, an ID groove behind
    // a lip) with everything above it, and a bar or blade cut as a full
    // disc would be revolved round the bar. Only the Facing kind, cut
    // with its nose, never undercuts: any other kind ahead is unknown.
    // The same holds for a turning kind on a mill-turn: the column grid
    // reads its undercuts the same way, so outside a lathe every turning
    // kind but nose-cut Facing ahead is unknown too.
    let lathe = crate::machine::kind_of_setup(world, setup) == crate::machine::Kind::Lathe;
    let facing = |a: &Ahead| a.kind == crate::operation::OpType::Facing && a.nose.is_some();
    let turning = |a: &Ahead| a.kind.info().family() == crate::operation::Family::Turn;
    if let Some(a) = ahead.iter().find(|a| !facing(a) && (lathe || turning(a))) {
        return Err(format!(
            "operation '{}' ahead is a turning pass other than facing - the column grid cannot read its removal",
            a.name
        ));
    }
    let min_r = ahead.iter().map(|a| a.nose.unwrap_or(a.radius)).filter(|r| *r > 0.0).fold(tool_r, f64::min);
    if !crosses {
        let held = stock_sim::carry::first_held(world, setup, min_r)?;
        return Ok(Some(PriorPlan { held, ahead: first, carried, box_xy: stock_sim::stock_box_xy(world, setup) }));
    }
    let held = Held::Carried(stock_sim::carry::first_carried(world, origin.as_deref(), min_r)?);
    let box_xy = stock_sim::stock_box_xy(world, origin.as_deref());
    Ok(Some(PriorPlan { held, ahead: first, carried, box_xy }))
}

/// The staleness story re-machining adds to `stale_reason`'s list of
/// live questions - asked LAST, after every question the operation can
/// answer about its own inputs. If the dependent still reads Stale
/// with all of those clean, its rest digest moved, and the only terms
/// that can move are a cutting predecessor's path or atom: a never
/// generated predecessor contributes a constant. So naming the first
/// cutting predecessor IS the honest attribution, whether that
/// operation itself reads Ok (it was generated after the dependent
/// was) or Stale (something ahead moved it, or the batch simply has
/// not run). The order law above is what makes "ahead" mean what the
/// machine means.
pub fn prior_stale(world: &World, name: &str, setup: Option<&str>) -> Option<String> {
    let chain = match chain_of(world, name, setup, false) {
        Ok(c) => c,
        Err(e) => return Some(e),
    };
    let crosses = chain.crosses();
    let origin = chain.origin().map(str::to_owned);
    match chain.into_ops().into_iter().find(|a| a.cut) {
        Some(a) if crosses => Some(format!(
            "operation '{}' ahead of it in the program, or a setup the stock is carried through, changed - regenerate the program in order",
            a.name
        )),
        Some(a) => Some(format!(
            "operation '{}' ahead of it in the program changed - regenerate the program in order",
            a.name
        )),
        None if crosses => Some(format!(
            "the stock carried from setup '{}' changed - regenerate the program in order",
            origin.unwrap_or_default()
        )),
        None => None,
    }
}
