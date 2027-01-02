//! The answers that the read of the spindle nose ([`super::nose_in_stock`], #10179) gave last. One `verify` asks for each operation two
//! times, the post and the Checks rows ask again, and between two edits the answer is the same.
//! Provenance: our own design, the content-keyed memo of `held_stock::memo` and `rest::carried_cache`.
//!
//! - **Keyed by all that the read takes**: the path, the nose and the uncut stock as they are, the engine, each setup with its machine
//!   and its stock, each operation of the program with its tool and the signatures of its path, and each pattern folder. A name is never
//!   enough. An input with no signature is not kept.
//! - **Pure fuel**: a hit is what the read would say. [`reads`] counts the reads, for the tests.
//! - **Bounded, freed with the document** ([`CAP`], [`clear`]). An answer has no mesh and no body in it.

use std::cell::{Cell, RefCell};
use std::hash::Hasher;

use flecs_ecs::core::EntityViewGet;

use super::nose_in_stock::Found;
use super::nose_in_stock_job::Job;
use crate::{model, setup};

/// How many answers are kept: more than a usual program has operations.
const CAP: usize = 256;

thread_local! {
    static LAST: RefCell<Vec<(u64, Found)>> = const { RefCell::new(Vec::new()) };
    static READS: Cell<u64> = const { Cell::new(0) };
}

/// Drop the kept answers (a document replaced or a new world made).
pub fn clear() {
    LAST.with(|l| l.borrow_mut().clear());
}

/// How many times this thread read a nose over its stock.
#[must_use]
pub fn reads() -> u64 {
    READS.with(Cell::get)
}

/// The key of `job` at the places of its folder; `None` where an input has no signature.
pub(super) fn key(job: &Job) -> Option<u64> {
    let world = job.world;
    let mut h = std::hash::DefaultHasher::new();
    let mut put = |text: String| {
        h.write(text.as_bytes());
        h.write_u8(0xff);
    };
    put(format!("{:?} {:?} {:?} {:?} {:?} {:?}", job.op_name, job.setup, job.nose, job.own_cut, job.radius, crate::stock_sim::carry_engine()));
    for (name, def) in crate::pattern_folder::folders(world) {
        put(format!("{name:?} {def:?}"));
    }
    let points = job.own.iter().flat_map(|t| [t.a, t.b, t.c]).chain(job.standing.iter().copied());
    points.flat_map(|p| [p.x, p.y, p.z]).for_each(|v| h.write_u64(v.to_bits()));
    h.write_usize(job.standing.len());
    h.write_u64(crate::path_sig::of(&job.path.moves));
    h.write_u64(crate::path_sig::poses(&job.path.moves));
    let setups = setup::names(world);
    let one = [None];
    let all: Vec<Option<&str>> = if setups.is_empty() { one.to_vec() } else { setups.iter().map(|s| Some(s.as_str())).collect() };
    for s in all {
        h.write(format!("{s:?} {:?} {:?}", s.and_then(|s| setup::def_of(world, s)), crate::setup_mount::machine_of(world, s)).as_bytes());
        // A carry that is refused has no stock to sign, and an operation of an other setup can be read all the same: not kept.
        crate::operation::write_setup_stock(world, s, &mut h)?;
    }
    for (name, e) in setup::operation_order(world) {
        let op = model::operation_of(world, &e)?;
        let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
        h.write(format!("{name:?} {op:?} {tool:?}").as_bytes());
        let sigs = e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| (t.path_sig(), t.pose_sig()));
        h.write(format!("{sigs:?}").as_bytes());
    }
    Some(h.finish())
}

/// The answer that is kept under `key`, or the one of `read`, kept for the next call.
pub(super) fn or_read(key: Option<u64>, read: impl FnOnce() -> Found) -> Found {
    if let Some(kept) = key.and_then(|key| LAST.with(|l| l.borrow().iter().find(|(k, _)| *k == key).map(|(_, found)| found.clone()))) {
        return kept;
    }
    READS.with(|n| n.set(n.get().saturating_add(1)));
    let found = read();
    if let Some(key) = key {
        LAST.with(|l| {
            let mut l = l.borrow_mut();
            l.insert(0, (key, found.clone()));
            l.truncate(CAP);
        });
    }
    found
}
