//! The rotary flute pass (`rotary_law::flute_into`, #7575) read again on
//! the machine that is mounted now (#7667).
//! What a rotary step does depends on the machine's chain (one A alone,
//! a pair with A or B outer: [`super::rotary_turns`]), and a machine is
//! no part of an operation's stamp: the post's live gate judges it here
//! and now, like the machine limits and the workholding. So a program
//! judged on one chain is judged again on the chain that will run it,
//! with no regenerate.
//!
//! - Only a path with a move that two chains can turn differently is
//!   read again (`verify::rotary_turns_matter`); every other path keeps
//!   its verdict for each machine.
//! - The read only adds findings. A cached finding stands until the
//!   operation is generated again. The field law's own findings do not
//!   depend on the machine, so they are not read a second time.
//! - An operation whose inputs moved is not read: the post refuses it as
//!   out of date already. Inputs that cannot be read fail closed.
//!
//! Provenance: our own live-gate pattern (`first_traverse_live`, #5769);
//! no vendor material.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, PoisonError};

use flecs_ecs::prelude::World;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::verify::{self, EnvelopeUnjudgedWhy, RotaryTurns, Warning};

use super::{GenError, Operation};

/// How many verdicts each memo remembers (one operation on one chain).
const CAP: usize = 32;

thread_local! {
    /// The verdicts by stamp, path and chain: no input is read for a hit.
    static MEMO: RefCell<VecDeque<(u64, Vec<Warning>)>> = const { RefCell::new(VecDeque::new()) };
}

/// The runs of the flute pass by their full input, for every thread: the
/// worker that generates pays for the first live read on the same chain.
static RUNS: Mutex<VecDeque<(u64, Vec<Warning>)>> = Mutex::new(VecDeque::new());

fn keep(kept: &mut VecDeque<(u64, Vec<Warning>)>, key: u64, w: &[Warning]) {
    if kept.len() >= CAP {
        kept.pop_front();
    }
    kept.push_back((key, w.to_vec()));
}

fn find(kept: &VecDeque<(u64, Vec<Warning>)>, key: u64) -> Option<Vec<Warning>> {
    kept.iter().find(|(k, _)| *k == key).map(|(_, w)| w.clone())
}

fn write_path(path: &Toolpath, h: &mut DefaultHasher) {
    for m in &path.moves {
        (m.kind == MoveKind::Rapid, m.rotary.map(f64::to_bits)).hash(h);
        [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z].map(f64::to_bits).hash(h);
        m.axis.map(|a| a.map(f64::to_bits)).hash(h);
    }
}

/// The pass's findings on this very input: `run` once, then remembered.
/// `rest` spells the inputs that are neither path nor mesh.
pub(super) fn once(path: &Toolpath, (part, stock): (&[Triangle], Option<&[Triangle]>), rest: &str, run: impl FnOnce() -> Vec<Warning>) -> Vec<Warning> {
    let mut h = DefaultHasher::new();
    rest.hash(&mut h);
    write_path(path, &mut h);
    for mesh in [Some(part), stock] {
        mesh.map(<[Triangle]>::len).hash(&mut h);
        for p in mesh.into_iter().flatten().flat_map(|t| [t.a, t.b, t.c]) {
            [p.x, p.y, p.z].map(f64::to_bits).hash(&mut h);
        }
    }
    let key = h.finish();
    if let Some(w) = find(&RUNS.lock().unwrap_or_else(PoisonError::into_inner), key) {
        return w;
    }
    let w = run();
    keep(&mut RUNS.lock().unwrap_or_else(PoisonError::into_inner), key, &w);
    w
}

/// Add what the flute pass finds on the mounted machine's chain to `out`.
pub(super) fn add(world: &World, op_name: &str, op: &Operation, path: &Toolpath, out: &mut Vec<Warning>) {
    let setup = op.setup.as_deref();
    if super::rotary_law::rotary_tolerance(&op.params).is_none() {
        return;
    }
    let turns = super::rotary_turns::of(crate::machine::of_setup(world, setup).1.as_ref());
    if !verify::rotary_turns_matter(&turns, path) {
        return;
    }
    let stamp = super::current_stamp(world, &op.tool, &op.src, &op.params, op_name, setup);
    if stamp.is_none() || stamp != op.stamp {
        return;
    }
    let mut h = DefaultHasher::new();
    format!("{stamp:?} {turns:?}").hash(&mut h);
    write_path(path, &mut h);
    let key = h.finish();
    let found = match kept_or(key, || judged(world, op_name, op, path, &turns)) {
        Ok(w) => w,
        Err(e) => {
            tracing::warn!("rotary verdict of {op_name} on the mounted machine: {e}");
            let at = path.moves.iter().position(|m| m.kind != MoveKind::Rapid).unwrap_or(0);
            vec![Warning::EnvelopeUnjudged { at, why: EnvelopeUnjudgedWhy::Unjudgeable }]
        }
    };
    verify::add_flute_hits(out, found);
}

/// The verdict kept under `key`, or the one `read` gives. A refusal is
/// never kept: it can be the machine's (an unstated `nose_to_axis`),
/// which the key does not hold.
fn kept_or(key: u64, read: impl FnOnce() -> Result<Vec<Warning>, GenError>) -> Result<Vec<Warning>, GenError> {
    if let Some(w) = MEMO.with(|m| find(&m.borrow(), key)) {
        return Ok(w);
    }
    let w = read()?;
    MEMO.with(|m| keep(&mut m.borrow_mut(), key, &w));
    Ok(w)
}

fn judged(world: &World, op_name: &str, op: &Operation, path: &Toolpath, turns: &RotaryTurns) -> Result<Vec<Warning>, GenError> {
    let job = super::collect_job(world, op, op_name)?;
    let Some(tolerance) = super::rotary_law::rotary_tolerance(&job.params) else { return Ok(Vec::new()) };
    let mut warns = Vec::new();
    let geom = job.tool.geom();
    let holder = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck);
    let cutter = verify::Cutter::of(&job.tool).with_body(&geom, &holder);
    let meshes = (&job.material.facets[..], job.stock_facets.as_deref());
    super::rotary_law::flute_into(&mut warns, path, meshes, &cutter, (tolerance, job.material.excess), (job.rotary_axis.0.as_ref(), turns));
    Ok(warns)
}

#[cfg(test)]
#[path = "rotary_live_tests.rs"]
mod tests;
