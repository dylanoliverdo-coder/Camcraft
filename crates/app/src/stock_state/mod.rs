//! Provenance: prefix replay of the current stock APIs, from the #6555 design.
//!
//! The job owns its input, including a cached base pinned against eviction.

mod key;
#[cfg(test)]
mod lifecycle_tests;
mod stage;
mod store;
#[cfg(test)]
pub(crate) mod tests;

use std::sync::Arc;

use camcraft_motion::cancel::check_inner;
use flecs_ecs::prelude::World;

use crate::cl::Move;
use crate::stock_sim::carry::Held;
use crate::stock_sim::{self, Dexel, SimOp, Stock};
use store::{ChainStore, State};

pub(super) use stage::{load_moves, stage, stage_rest};
pub(crate) use store::reset;

/// The exact cuts of `ops`: tools, moves and poses, for the key of a grid that they alone make (#9212).
pub(super) fn key_of(ops: &[super::ahead::Ahead]) -> u64 {
    ops.iter().filter(|a| a.cut).fold(0, |key, a| key::next(key, a, a.nose.map_or(a.path, |n| a.path ^ n.to_bits().rotate_left(1)), &a.moves))
}

/// Number of operations swept by this world's column prefix cache.
#[must_use]
pub fn op_sweeps(world: &World) -> usize {
    store::of(world).op_sweeps()
}

/// Number of prior reads that needed a sweep beyond the cached prefix.
#[must_use]
pub fn chain_misses(world: &World) -> usize {
    store::of(world).chain_misses()
}

pub(super) fn copy_moves(moves: &[Move]) -> Vec<Move> {
    #[cfg(test)]
    record_move_copies(moves.len());
    moves.to_vec()
}

#[cfg(test)]
thread_local! {
    static READ_COSTS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    static PREFIX_CHECKPOINT: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn read_costs() -> (usize, usize) {
    READ_COSTS.with(std::cell::Cell::get)
}

#[cfg(test)]
fn record_stage() {
    READ_COSTS.with(|costs| {
        let (stages, copies) = costs.get();
        costs.set((stages + 1, copies));
    });
}

#[cfg(test)]
fn record_move_copies(count: usize) {
    READ_COSTS.with(|costs| {
        let (stages, copies) = costs.get();
        costs.set((stages, copies + count));
    });
}

#[cfg(test)]
fn with_prefix_checkpoint<T>(checkpoint: impl FnMut() + 'static, run: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            PREFIX_CHECKPOINT.with(|slot| *slot.borrow_mut() = None);
        }
    }
    let _reset = Reset;
    PREFIX_CHECKPOINT.with(|slot| *slot.borrow_mut() = Some(Box::new(checkpoint)));
    run()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Left,
    Sure,
}

/// One content-keyed grid in the world's store (#7577): a crossing
/// prior (`rest::PriorPlan` of a plan carried through a setup turn),
/// served on a hit and swept by its caller only on a miss. Staged with the
/// world, read on the job thread; the store is the world's own, so it is
/// freed with the document and shared by every generation of it.
pub(super) struct Keyed {
    store: Arc<ChainStore>,
    key: u64,
}

pub(super) fn keyed(world: &World, key: u64) -> Keyed {
    Keyed { store: store::of(world), key }
}

impl Keyed {
    /// The grid under the key, or `compute`'s, kept for the next read.
    /// A failed or cancelled `compute` keeps nothing.
    pub(super) fn get_or(&self, compute: impl FnOnce() -> Result<Dexel, String>) -> Result<Dexel, String> {
        if let Some((_, Ok(hit))) = self.store.deepest(Kind::Left, self.key, &[self.key], false) {
            return Ok((*hit).clone());
        }
        let dex = compute()?;
        let mut pending = self.store.pending();
        pending.push(Kind::Left, self.key, Ok(Arc::new(dex.clone())));
        // A cancel between the sweep and the publish keeps nothing; the grid stands.
        let _ = self.store.publish(Kind::Left, self.key, self.key, pending);
        Ok(dex)
    }
}

pub(super) enum Source {
    Batch(Box<Held>),
    Chain(Box<Plan>),
}

#[derive(Clone, Copy)]
struct Cutter {
    radius: f64,
    ball: bool,
    cone: Option<f64>,
    corner: Option<f64>,
    drill: bool,
}

impl Cutter {
    fn of(op: &super::ahead::Ahead) -> Self {
        Self { radius: op.radius, ball: op.ball, cone: op.cone, corner: op.corner, drill: op.drill }
    }

    fn atom(self, moves: &[Move]) -> SimOp<'_> {
        SimOp { moves, radius: self.radius, ball: self.ball, cone: self.cone, corner: self.corner }
    }
}

struct Run {
    cutter: Cutter,
    moves: Arc<[Move]>,
}

impl Run {
    fn atom(&self) -> SimOp<'_> {
        self.cutter.atom(&self.moves)
    }
}

type Bounds = (f64, f64, f64, f64);

pub(super) struct Plan {
    store: Arc<ChainStore>,
    root: u64,
    keys: Vec<u64>,
    left: (usize, State),
    sure: Option<(usize, State)>,
    runs_from: usize,
    /// From `runs_from` on. A plan for verify has each one: a rapid down is read against the moves (#9581).
    runs: Vec<Run>,
    cap: Option<(Bounds, Vec<Run>)>,
    batch: bool,
}

impl Plan {
    /// The cut of each operation of a plan for verify.
    pub(super) fn atoms(&self) -> impl Iterator<Item = SimOp<'_>> {
        self.runs.iter().map(Run::atom)
    }

    pub(super) fn simulate(&self, kind: Kind, cap_box: bool) -> Result<Dexel, String> {
        check_inner().map_err(|e| e.to_string())?;
        let (start, base) = match kind {
            Kind::Left => &self.left,
            Kind::Sure => self.sure.as_ref().ok_or("only a same-setup column stock has a sure grid")?,
        };
        let fresh = self.store.deepest(kind, self.root, &self.keys, self.batch)
            .filter(|(i, _)| i >= start);
        let (start, base) = fresh.as_ref().map_or((*start, base), |(i, state)| (*i, state));
        let dex = base.as_deref().map_err(|e| e.to_string())?.clone();
        if start < self.keys.len() {
            return self.extend(kind, start, dex, cap_box);
        }
        Ok(self.finish(dex, cap_box))
    }

    fn finish(&self, mut dex: Dexel, cap_box: bool) -> Dexel {
        if cap_box && let Some((bounds, runs)) = &self.cap {
            let ops: Vec<_> = runs.iter().map(Run::atom).collect();
            if let Some(top) = stock_sim::sure_box_top(&ops, *bounds, dex.stock_z) {
                stock_sim::cap_finite_top(&mut dex, top);
            }
        }
        dex
    }

    fn extend(&self, kind: Kind, start: usize, dex: Dexel, cap_box: bool) -> Result<Dexel, String> {
        self.store.miss();
        let mut pending = self.store.pending();
        let runs = &self.runs[start - self.runs_from..];
        let mut held = Held::Plain(Stock::Column(dex));
        let mut refusal = None;
        if self.batch {
            if let Err(e) = cut_batch(kind, &mut held, runs) {
                if e == crate::machining2d::GenError::Cancelled.to_string() {
                    return Err(e);
                }
                refusal = Some(Arc::<str>::from(e));
            }
        } else {
            for (run, &key) in runs.iter().zip(&self.keys[start..]) {
                check_inner().map_err(|e| e.to_string())?;
                self.store.sweep();
                if let Err(e) = cut_one(kind, &mut held, run) {
                    refusal = Some(Arc::<str>::from(e));
                    break;
                }
                let grid = column(&mut held)?;
                pending.push(kind, key, Ok(Arc::new(grid.clone())));
                #[cfg(test)]
                PREFIX_CHECKPOINT.with(|slot| {
                    if let Some(checkpoint) = slot.borrow_mut().as_mut() {
                        checkpoint();
                    }
                });
            }
        }
        let tail = *self.keys.last().ok_or("the stock chain has no cutting predecessor")?;
        if let Some(error) = &refusal {
            pending.push(kind, tail, Err(Arc::clone(error)));
        }
        let result = match refusal {
            Some(error) => Err(error.to_string()),
            None => held.into_tops().map(|d| self.finish(d, cap_box)),
        };
        self.store.publish(kind, self.root, tail, pending).map_err(|e| e.to_string())?;
        result
    }
}

fn column(held: &mut Held) -> Result<&mut Dexel, String> {
    let Held::Plain(Stock::Column(dex)) = held else {
        return Err("only a same-setup column stock can use the stock chain".into());
    };
    Ok(dex)
}

fn cut_one(kind: Kind, held: &mut Held, run: &Run) -> Result<(), String> {
    let op = run.atom();
    match kind {
        Kind::Left if run.cutter.drill => held.simulate_drill(&[op]),
        Kind::Left => held.simulate(&[op]),
        Kind::Sure => stock_sim::simulate_sure(column(held)?, &[op]).map_err(|e| e.to_string()),
    }
}

fn cut_batch(kind: Kind, held: &mut Held, runs: &[Run]) -> Result<(), String> {
    match kind {
        Kind::Left => {
            let atoms: Vec<_> = runs.iter().map(|r| (r.atom(), r.cutter.drill)).collect();
            super::simulate_ahead(held, &atoms)
        }
        Kind::Sure => {
            let atoms: Vec<_> = runs.iter().map(Run::atom).collect();
            stock_sim::simulate_sure(column(held)?, &atoms).map_err(|e| e.to_string())
        }
    }
}
