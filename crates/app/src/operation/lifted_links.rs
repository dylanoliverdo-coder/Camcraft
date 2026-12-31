//! #8946: a 2D program that the post holds, because the rapid of a link goes through standing stock.
//!
//! Each link of such a program that crosses under the clearance plane goes straight up to it, across, and straight down to its own
//! end point. This edits the finished path: the cuts, their order and each entry stay. All the laws that judged the plan then judge
//! the lifted path, and [`super::way_down`] reads each way down over the whole disc of the tool. When the lifted path does not post,
//! has a finding that the plan does not have, or comes down on stock, the plan goes out as it is.
//!
//! A path is judged at its own place only, so an operation that a pattern folder copies is never lifted ([`at_a_copy`]).
//!
//! Provenance: the clearance-plane link of [`super::fixture_route`]; no vendor material consulted.

use std::mem::discriminant;

use flecs_ecs::prelude::{Entity, World};

use super::OpParams;
use super::drill_prior::PriorCell;
use super::fixture_route::{rapid_runs, routable, splice, up_across_down};
use super::way_down::all_open;
use crate::cl::{Move, Toolpath, lattice};
use crate::machining2d::GenError;
use crate::pattern_folder::{enabled_offsets, folder_of_member};
use crate::tools::{Tool, ToolKind};
use crate::verify::{Warning, moves_named};

/// The note of a lifted path. [`at_a_copy`] reads it.
pub const LIFTED_NOTE: &str = "Links: one or more rapids between two cuts go over the clearance plane, because stock stands in their way; the cuts are not changed";

type Judged = Result<(Toolpath, Vec<Warning>), GenError>;

/// Where a link crosses, and what comes down after it.
pub(super) struct Lifts {
    pub clearance: f64,
    pub stock_top: f64,
    pub radius: f64,
    pub corner: f64,
}

impl Lifts {
    pub fn of(tool: &Tool, clearance: f64, stock_top: f64) -> Self {
        let corner = if tool.kind == ToolKind::BullNose { tool.corner_r } else { 0.0 };
        Self { clearance, stock_top, radius: tool.diameter / 2.0, corner }
    }
}

/// Whether the links of this operation can be lifted.
pub(super) fn may_lift(world: &World, op_name: &str, params: &OpParams) -> bool {
    use OpParams as P;
    matches!(params, P::Pocket { .. } | P::Adaptive2D { .. } | P::Offset2D { .. } | P::Circular { .. } | P::Contour { .. })
        && !copied(world, op_name)
}

/// Whether a pattern folder cuts this operation at a second place.
fn copied(world: &World, op_name: &str) -> bool {
    folder_of_member(world, op_name).is_some_and(|(_, folder)| enabled_offsets(&folder).iter().any(|(_, shift)| *shift != [0.0; 3]))
}

/// A lifted path that a pattern folder now copies: no law read its links at the copies, so it is not current.
pub(super) fn at_a_copy(world: &World, entity: &Entity, op_name: &str) -> bool {
    let lifted = |t: &crate::schema::Toolpath| t.path.notes.iter().any(|n| n == LIFTED_NOTE);
    crate::model::with_toolpath(world, entity, lifted).unwrap_or(false) && copied(world, op_name)
}

/// `path` as `judge` reads it, or with its links lifted where only that lets it post. A clearance plane under the top of the stock
/// lifts nothing: the stock can stand in a link at that height, where the rapid law can read past a sliver of it.
pub(super) fn judged(
    path: Toolpath,
    lifts: Option<&Lifts>,
    prior: &mut PriorCell,
    mut judge: impl FnMut(Toolpath, &mut PriorCell) -> Judged,
) -> Judged {
    let Some(lifts) = lifts.filter(|l| l.clearance >= l.stock_top) else { return judge(path, prior) };
    let plan = judge(path.clone(), prior)?;
    let Some((lifted, index)) = lift(path, lifts.clearance, &plan.1) else { return Ok(plan) };
    camcraft_motion::cancel::check_inner()?;
    let second = judge(lifted, prior);
    camcraft_motion::cancel::check_inner()?;
    match second {
        Ok((mut path, warns)) if posts(&warns, &plan.1, &index) && all_open(&path, lifts, prior.sure()) => {
            path.notes.push(LIFTED_NOTE.to_owned());
            Ok((path, warns))
        }
        _ => Ok(plan),
    }
}

/// `path` with each link that crosses under `clearance` at that height or over it, and the new index of each old move. Not the
/// named links alone: the rapid law reads the disc of the tool at points, so a link that it does not name can go through a sliver.
/// `None` where a rapid that `warns` names is in no such link: its finding would stay.
fn lift(path: Toolpath, clearance: f64, warns: &[Warning]) -> Option<(Toolpath, Vec<usize>)> {
    let mut struck: Vec<usize> = warns.iter().filter_map(|w| if let Warning::RapidInStock { at } = *w { Some(at) } else { None }).collect();
    if struck.is_empty() || !routable(&path) {
        return None;
    }
    let mut swaps = Vec::new();
    for (i, j) in rapid_runs(&path) {
        let run = path.moves.get(i..=j)?;
        if !run.iter().any(|m| across(m) && m.from.z.min(m.to.z) < clearance) {
            continue;
        }
        if path.comps.iter().any(|c| c.first <= j && i <= c.last) {
            return None;
        }
        let top = run.iter().fold(lattice(clearance), |z, m| z.max(m.from.z).max(m.to.z));
        struck.retain(|at| !(i..=j).contains(at));
        swaps.push((i, j, up_across_down(run, top)));
    }
    struck.is_empty().then(|| splice(path, swaps))
}

fn across(m: &Move) -> bool {
    m.from.x != m.to.x || m.from.y != m.to.y
}

/// Whether a path with the findings `warns` posts, and has no finding that the plan (`before`) does not have at the same move.
fn posts(warns: &[Warning], before: &[Warning], index: &[usize]) -> bool {
    let moved = |w: &Warning| moves_named(w).map(|at| at.and_then(|i| index.get(i).copied()));
    let known = |w: &Warning| before.iter().any(|b| discriminant(b) == discriminant(w) && moved(b) == moves_named(w));
    warns.iter().all(|w| !w.blocks_post() && known(w))
}

#[cfg(test)]
#[path = "lifted_links_tests.rs"]
mod tests;
