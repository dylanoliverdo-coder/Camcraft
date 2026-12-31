//! The laws of the part on a turn that the machine makes on its own way, as
//! the machine turns it (#9846). Generation reads such a swing on the way
//! that the path states. It does not know the machine, and a machine can
//! change with no new generation. The joints that the post writes can turn
//! on a different way ([`crate::pole_swing`]), so the post gate reads that
//! way live, against the parts and the raw stock as they stand now.
//!
//! Provenance: our own design (`docs/decisions/9846-part-laws-pole-b.md`)
//! over the swept solid test of `verify::solid`. No vendor material consulted.
//!
//! ## The law
//!
//! - A swing that enters a part on the way of the machine, and not on the
//!   stated way, is refused. What the stated way enters is the finding of
//!   generation, with the allowances of its kind (a mark, a chamfer).
//! - The shank and the holder are read apart from the edge, so an allowed cut
//!   of the edge does not hide them.
//! - A rapid swing is read against the raw stock too. The metal that an
//!   operation ahead cut away is not known here, so it counts as there. A
//!   strike counts also where the stated way meets the stock: that is not
//!   always a finding of generation.

use flecs_ecs::prelude::World;

use super::generate::stock_to_leave_of;
use super::job::collect_one;
use super::material::GOUGE_TOL;
use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::model;
use crate::pole_swing::{JointsOf, Swings};
use crate::schema::Operation;
use crate::swing_pieces::Pieces;
use crate::verify::{self, Cutter, SolidLaw, Warning};

/// Sample spacing on an arc in a vertical plane, mm (`generate::contain_into`).
/// The pieces of a swing are straight: only its stated way can have an arc.
const STEP: f64 = 0.25;

/// What the machine enters on a swing, by operation: the gate's refusals.
/// `joints` is of the script that writes the program: the mounted post, or one
/// that is given at the post.
pub(crate) fn problems(world: &World, joints: &JointsOf<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for (name, e) in crate::setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.suppressed) else { continue };
        let Some(cache) = model::toolpath_of(world, &e) else { continue };
        let Some(m) = crate::machine::of_setup(world, op.setup.as_deref()).1 else { continue };
        if let Some(swings) = crate::pole_swing::of(&m, &cache.path, joints(op.setup.as_deref())) {
            out.extend(of_op(world, &name, &op, &swings));
        }
    }
    out
}

fn of_op(world: &World, name: &str, op: &Operation, swings: &Swings) -> Vec<String> {
    let unread = |why: &str| format!("{name}: a turn that this machine makes on its own way cannot be checked against the part: {why}");
    let job = match crate::rest::as_alone(|| collect_one(world, op, name)) {
        Ok(job) => job,
        Err(e) => return vec![unread(&e.to_string())],
    };
    let geom = job.tool.geom();
    let stack = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck.clone());
    let cutter = Cutter::of(&job.tool).with_body(&geom, &stack);
    let cutter = super::thread_op::root_cutter(cutter, &job.tool, &job.params);
    let floor = verify::excess_floor_for(GOUGE_TOL, job.material.excess, job.material.file_tolerance).unwrap_or(GOUGE_TOL);
    // The edge has the budget that generation gives it: an undersize wall, and
    // the tolerance of a finish.
    let edge = floor + (-stock_to_leave_of(&job.params)).max(0.0);
    let edge = super::fidelity_law::finish_tol_of(&job.params).map_or(edge, |t| edge.max(t));
    let judge = Judge { swings, cutter: &cutter, edge, floor };

    let mut out = Vec::new();
    for (part, facets) in super::copy_parts::named_parts(world, op) {
        match judge.entered(&facets, |_| true, true) {
            Ok(None) => {}
            Ok(Some(at)) => out.push(format!(
                "{name}: this machine turns its rotaries on a different way than the path states, and on it the tool goes into the part '{part}' (move {}) - move the tool away from the part before this turn",
                at + 1
            )),
            Err(Unread) => out.push(unread(&format!("the tool or the part '{part}' gives no solid to check"))),
        }
    }
    if out.is_empty()
        && let Some(stock) = super::stock_top_law::kerf_stock(job.stock_facets.as_deref(), &job.src, &job.material.facets).filter(|f| !f.is_empty())
    {
        match judge.entered(stock, |kind| kind == MoveKind::Rapid, false) {
            Ok(None) => {}
            Ok(Some(at)) => out.push(format!(
                "{name}: this machine turns its rotaries on a different way than the path states, and on it the rapid at move {} goes through the raw stock - move the tool away from the stock before this turn",
                at + 1
            )),
            Err(Unread) => out.push(unread("the tool or the stock gives no solid to check")),
        }
    }
    out
}

/// The 'Do not touch' law of the post on a cached path: on the stated way, and
/// then on the way that the machine turns (`joints` as in [`problems`]).
pub(super) fn clearance_problems(world: &World, op: &Operation, path: &Toolpath, spec: &verify::AvoidSpec, joints: &JointsOf<'_>) -> Vec<String> {
    let problems = super::avoid::clearance_problems(path, spec, Some);
    if !problems.is_empty() {
        return problems;
    }
    let machine = crate::machine::of_setup(world, op.setup.as_deref()).1;
    let swings = machine.and_then(|m| crate::pole_swing::of(&m, path, joints(op.setup.as_deref())));
    swings.map_or(problems, |s| super::avoid::clearance_problems(&s.posted.path, spec, |at| s.posted.source(at)))
}

/// No verdict: the tool or the mesh gives no solid.
struct Unread;

struct Judge<'a> {
    swings: &'a Swings,
    cutter: &'a Cutter,
    /// The budget of the cutting edge, mm.
    edge: f64,
    /// The budget of the shank and the holder, mm.
    floor: f64,
}

impl Judge<'_> {
    /// The first move of a kind that `read` takes that enters `facets` as the
    /// machine turns. With `not_stated`, a move that enters them as the path
    /// states it too does not count.
    fn entered(&self, facets: &[Triangle], read: impl Fn(MoveKind) -> bool, not_stated: bool) -> Result<Option<usize>, Unread> {
        type Law = fn(&Toolpath, &[Triangle], &Cutter, &SolidLaw) -> Vec<Warning>;
        let laws: [(Law, f64); 2] = [(verify::solid_hits, self.edge), (verify::stack_hits, self.floor)];
        let mut first: Option<usize> = None;
        for (law, allow) in laws {
            let law_at = SolidLaw { step: STEP, allow, hole_walls: false };
            let hits = |way: &Pieces| -> Result<Vec<usize>, Unread> {
                let mut out = Vec::new();
                for w in law(&way.path, facets, self.cutter, &law_at) {
                    let (Warning::Gouge { at } | Warning::RapidInPart { at } | Warning::ShankHit { at, .. }) = w else { return Err(Unread) };
                    if way.path.moves.get(at).is_some_and(|m| read(m.kind)) {
                        out.extend(way.source(at));
                    }
                }
                Ok(out)
            };
            let posted = hits(&self.swings.posted)?;
            if posted.is_empty() {
                continue;
            }
            let stated = if not_stated { hits(&self.swings.stated)? } else { Vec::new() };
            let new = posted.into_iter().find(|at| !stated.contains(at));
            first = first.into_iter().chain(new).min();
        }
        Ok(first)
    }
}

#[cfg(test)]
#[path = "part_pole_b_tests.rs"]
mod tests;
