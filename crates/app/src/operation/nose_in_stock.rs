//! #10179: the spindle nose against the stock while the tool cuts. The laws of the path read the tool, the shank and the holder
//! against the stock, and none read the nose that stands on the top of them. A short tool in a deep channel took the nose into the
//! two walls, and the job posted.
//!
//! The read is live and never kept with the path, as the way up of a leaning tool ([`super::tilted_retract`]). It takes the nose
//! that this law takes (the machine's stated body on the top of the assembly), and the stock that stands after the cuts ahead in
//! the program that posts ([`crate::rest::posted_plan`]).
//!
//! What it does not read it names ([`not_judged`]), and only for an operation whose assembly goes under the top of its stock: a
//! tool over the stock needs no read. Clear is a proof: the nose is over all that stands, or a field that is nowhere under the stock
//! is clear of it on each part of each move ([`Nose::surely_clear`]). Where neither is so, and no hit is found, the job is named.
//!
//! Provenance: our own reading of the shop rule that the spindle stays clear of standing stock (machine-tool handbooks); no
//! vendor material consulted.

use flecs_ecs::prelude::World;

use super::Operation;
use super::material::GOUGE_TOL;
use super::nose_in_stock_field::{beside, own_cut, own_stock};
use super::nose_in_stock_job::Job;
use super::nose_in_stock_memo as memo;
use super::tilted_retract::{cutter_of, moved};
use crate::cl::Toolpath;
use crate::geometry::Aabb;
use crate::machine::{Kind, Machine};
use crate::model;
use crate::verify::{Nose, NoseHit, Warning};

/// The start of the coverage line.
pub const NOT_JUDGED: &str = "spindle nose not checked against the stock while the tool cuts";

pub(super) const NO_NUMBER: &str = "a position or a size is not a number";
const LEANS: &str = "the tool leans or the part turns";
pub(super) const COPY: &str = "a copy in a pattern folder or the block of a different folder is near";
/// What the law says for one operation.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Found {
    Clear,
    Hold(NoseHit, bool),
    Unread(String),
}

/// The finding that holds the post of `op`.
pub(super) fn judge(world: &World, op_name: &str, op: &Operation, path: &Toolpath) -> Option<Warning> {
    match found(world, op_name, op, path) {
        // Rough triangles ask for a gap over the stock, and a tool that is only longer by the depth does not make it.
        Found::Hold(NoseHit { at, deep }, near) => {
            let gap = super::material::judged_excess(world, op.setup.as_deref(), &op.src) - GOUGE_TOL;
            Some(Warning::NoseInStock { at, short_mm: deep + gap.max(0.0), near })
        }
        Found::Clear | Found::Unread(_) => None,
    }
}

/// The coverage line: each operation of the program whose nose goes under the top of the stock with no answer, by its reason.
#[must_use]
pub fn not_judged(world: &World) -> Option<String> {
    let mut by_reason: Vec<(String, Vec<String>)> = Vec::new();
    for (name, e) in crate::posting::program_ops(world).ok()? {
        let (Some(op), Some(cache)) = (model::operation_of(world, &e), model::toolpath_of(world, &e)) else { continue };
        let Found::Unread(why) = found(world, &name, &op, &cache.path) else { continue };
        match by_reason.iter_mut().find(|(w, _)| *w == why) {
            Some((_, names)) => names.push(name),
            None => by_reason.push((why, vec![name])),
        }
    }
    let clauses: Vec<String> = by_reason.iter().map(|(why, names)| format!("{why} ({})", names.join(", "))).collect();
    (!clauses.is_empty()).then(|| format!("{NOT_JUDGED}: {}", clauses.join("; ")))
}

fn found(world: &World, op_name: &str, op: &Operation, path: &Toolpath) -> Found {
    use crate::tools::ToolKind as T;
    let setup = op.setup.as_deref();
    let kind = crate::part_in_spindle::work_kind(world, setup);
    let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
    // A turning tool stands in no spindle. A lost tool is refused by its own name.
    if path.moves.is_empty() || !matches!(kind, Kind::Mill | Kind::MillTurn) || tool.is_none_or(|t| matches!(t.kind, T::Turning | T::Groove | T::Thread | T::Form)) {
        return Found::Clear;
    }
    let machine = crate::machine::of_setup(world, setup).1;
    let housing = crate::fixture_struck::housing_of(machine.as_ref());
    let cutter = match cutter_of(world, op) {
        Ok(cutter) => cutter,
        Err(_) => return Found::Unread("the tool cannot be read".into()),
    };
    let allow = GOUGE_TOL - super::material::judged_excess(world, setup, &op.src);
    let nose = Nose::on(&cutter, housing.map_or(0.0, |h| h.0), allow);
    let own = match own_stock(world, op_name, op, cutter.radius) {
        Ok(Some(own)) => own,
        Ok(None) => return Found::Clear,
        Err(why) => return Found::Unread(why),
    };
    let standing = super::standing_top::corners(world, op_name, setup);
    let Some(all) = crate::setup_align::bounds(own.iter().flat_map(|t| [t.a, t.b, t.c]).chain(standing.iter().copied())) else { return Found::Clear };
    if !path.all_finite() {
        return Found::Unread(NO_NUMBER.into());
    }
    // Where the program has the path over a block, from the one place over the one block that is read here.
    let places = crate::rest::places(world, op_name);
    let Ok(beside) = beside(world, op_name, op, cutter.radius) else { return Found::Unread(COPY.into()) };
    let bases = || std::iter::once(&[0.0; 3]).chain(&beside);
    let mut shifts: Vec<[f64; 3]> = places.iter().flat_map(|p| bases().map(move |b| [p[0] - b[0], p[1] - b[1], p[2] - b[2]])).collect();
    shifts.push([0.0; 3]);
    let block = |d: &[f64; 3]| Aabb { min: moved(all.min, d.map(|v| -v)), max: moved(all.max, d.map(|v| -v)) };
    if !Nose::stands_on(path) {
        let len = housing.map_or(0.0, |h| h.1);
        // What stands over the stated nose, or over the tool where none is stated, has no width that is known.
        let unstated = housing.is_none() || machine.as_ref().is_some_and(|m| m.spindle_nose_only);
        let over = Nose { foot: nose.foot + len, ..nose };
        let near = |b: &Aabb| (housing.is_some() && nose.leans_into(path, len, b)) || (unstated && over.any_width_leans_into(path, b));
        return if shifts.iter().map(block).any(|b| near(&b)) { Found::Unread(LEANS.into()) } else { Found::Clear };
    }
    let under = |n: &Nose| shifts.iter().any(|d| n.goes_under(path, all.max.z - d[2]));
    if !under(&nose) {
        return Found::Clear;
    }
    if path.moves.iter().any(|m| m.rotary.is_some()) {
        return Found::Unread(LEANS.into());
    }
    let Some((_, len)) = housing else { return Found::Unread(no_nose(machine.as_ref())) };
    if kind == Kind::MillTurn {
        return Found::Unread("the machine is a mill-turn".into());
    }
    let own_cut = match own_cut(world, op_name, path) {
        Ok(own_cut) => own_cut,
        Err(why) => return Found::Unread(why),
    };
    let job = Job { world, op_name, setup, path, nose, own_cut, own: &own, standing: &standing, radius: cutter.radius, copies: None };
    let there = memo::or_read(memo::key(&job), || job.at_each_place(&places, &beside));
    if there != Found::Clear {
        return there;
    }
    // #7251: the nose is read, and the wider head over it is not stated.
    let head = Nose { foot: nose.foot + len, ..nose };
    if machine.is_some_and(|m| m.spindle_nose_only) && under(&head) {
        return Found::Unread("the machine states the spindle nose only, and the head above it goes under the top of the stock".into());
    }
    Found::Clear
}

fn no_nose(machine: Option<&Machine>) -> String {
    match machine {
        Some(m) if m.model.is_empty() => "the machine states no spindle body diameter and length".into(),
        Some(m) => format!("machine '{}' states no spindle body diameter and length", m.model),
        None => "no machine is mounted".into(),
    }
}
