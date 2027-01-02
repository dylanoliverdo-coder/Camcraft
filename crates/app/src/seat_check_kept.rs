//! The findings of a document, judged once for each state of it (`seat_check`).
//! A post asks for them several times, and so do the Issues and MCP.
//! Provenance: our own design, the content-keyed memo of `held_stock_memo`.
//!
//! - **Keyed by everything the check reads**: each setup with its stock and
//!   its machine, each operation of the program with its paths and its
//!   status, the ones that a pattern folder cuts at its other copies only (#9101),
//!   each model with its place, its part or fixture record, how exact it
//!   is, and its very mesh. An operation with no path is in the key as such.
//! - **One state only**: the last one.

use std::cell::{Cell, RefCell};
use std::hash::Hasher;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::{Finding, bed, in_a_jaw, of_setup, own, real_bed};
use crate::held_stock::{self, Meshes};
use crate::{active_program, fixture, model, operation, part_in_spindle, setup};

type Last = (u64, Meshes, Vec<Finding>);

thread_local! {
    static LAST: RefCell<Option<Last>> = const { RefCell::new(None) };
    static JUDGED: Cell<u64> = const { Cell::new(0) };
}

/// How many times this thread judged a document: a repeated question does not
/// count.
#[must_use]
pub fn judgements() -> u64 {
    JUDGED.with(Cell::get)
}

/// Drop the kept answer, as for a new document.
pub fn forget() {
    LAST.with(|l| *l.borrow_mut() = None);
}

/// Does the kept answer hold the mesh that `w` points at?
pub(crate) fn keeps(w: &std::sync::Weak<[crate::geometry::Triangle]>) -> bool {
    LAST.with(|l| l.borrow().as_ref().is_some_and(|(_, meshes, _)| meshes.has(w)))
}

/// [`super::findings`].
pub(super) fn findings(world: &World) -> Vec<Finding> {
    let (sum, meshes) = (sum(world), Meshes::of(world));
    let kept = LAST.with(|l| l.borrow().as_ref().filter(|(s, m, _)| Some(*s) == sum && *m == meshes).map(|l| l.2.clone()));
    if let Some(kept) = kept {
        return kept;
    }
    JUDGED.with(|j| j.set(j.get() + 1));
    let out = all(world);
    if let Some(sum) = sum {
        LAST.with(|l| *l.borrow_mut() = Some((sum, meshes, out.clone())));
    }
    out
}

/// `None` when a stock cannot be read: then nothing is kept.
fn sum(world: &World) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    h.write(format!("{:?} {:?}", crate::stock_sim::carry_engine(), part_in_spindle::work_kind(world, None)).as_bytes());
    operation::write_setup_stock(world, None, &mut h);
    for s in setup::names(world) {
        let taken = held_stock::taken(world, Some(&s));
        let kind = part_in_spindle::work_kind(world, Some(&s));
        // The very machine: the stock does not go from one to another of the same kind either.
        let machine = crate::setup_mount::machine_of(world, Some(&s));
        h.write(format!("{s:?} {:?} {taken:?} {kind:?} {machine:?}", setup::def_of(world, &s)).as_bytes());
        // No stock is a state too, and `taken` says where a carried one is from.
        let read = operation::write_setup_stock(world, Some(&s), &mut h).is_some();
        h.write_u8(u8::from(read));
        h.write(format!("{:?}", setup::stock_entity(world, Some(&s)).and_then(|e| model::stock_def_of(world, &e))).as_bytes());
    }
    for (n, e) in active_program::active(world) {
        let op = model::operation_of(world, &e)?;
        let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
        let sigs = e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| (t.path_sig(), t.pose_sig()));
        h.write(format!("{n:?} {op:?} {tool:?} {sigs:?} {:?}", operation::status_of(world, &e)).as_bytes());
    }
    // In a fixed order: the names come from a hash set.
    let off: std::collections::BTreeSet<String> = crate::pattern_folder::off_their_place(world, None).into_iter().collect();
    h.write(format!("{off:?}").as_bytes());
    for (n, e) in model::model_entities(world) {
        let part = crate::setup_align::is_part(world, &e);
        // How exact its mesh is decides if the mesh judges it.
        let chord = crate::model_fidelity::chord_of(world, &e);
        h.write(format!("{n:?} {part} {chord:?} {:?} {:?}", model::transform_of(world, &e), fixture::def_of(world, &e)).as_bytes());
    }
    Some(h.finish())
}

/// Every setup, judged now.
fn all(world: &World) -> Vec<Finding> {
    let mut out = Vec::new();
    let names = setup::names(world);
    if names.is_empty() {
        // A document that declares no setup still has a stock and fixtures (#8378).
        own::of_setup(world, None, &mut out);
        in_steel(world, None, "", &mut out);
    }
    for name in names {
        let from = held_stock::taken(world, Some(&name)).map(|t| t.1);
        match from.clone() {
            Some(from) => of_setup(world, name.clone(), from, &mut out),
            None => own::of_setup(world, Some(&name), &mut out),
        }
        // Whatever the stock is, also one that cannot be read.
        in_steel(world, Some(&name), from.as_deref().unwrap_or(&name), &mut out);
    }
    super::stray_jaw::judge(world, &mut out);
    out
}

/// The blocks in the steel of each vise of a setup. The jaws are first: the seat has named
/// steel in a jaw only, and `in_a_jaw` reads which (`Finding::in_jaw`). `real_bed` is last: it adds
/// to the others and changes none of them.
fn in_steel(world: &World, declared: Option<&str>, from: &str, out: &mut Vec<Finding>) {
    in_a_jaw::judge(world, declared, from, out);
    bed::judge(world, declared, from, out);
    real_bed::judge(world, declared, from, out);
}
