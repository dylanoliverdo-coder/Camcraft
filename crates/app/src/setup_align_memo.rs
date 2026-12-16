//! The model bounds in a setup's frame, folded and kept (#5933). The
//! operation status resolves its Top/Bottom of Model heights through
//! them several times a frame, and each call copied every model's mesh
//! twice. The fold reads the points of `facets_in`, in the same order
//! and under the same pose, in place.
//!
//! An answer is kept for its exact inputs: each kept body's facet
//! allocation (a `Weak`, compared by pointer: a replaced or released mesh
//! never hits, and the `Weak` keeps the allocation from being written in
//! place), its length and the bits of the pose it is bounded under, in
//! model order. Equal inputs give the same bits, so a kept answer is the
//! answer: the stamp, the heights and the stock fit read the same value.
//!
//! Memory: a `Weak` keeps the allocation of a dropped mesh (its
//! triangles are inline in it) until the entry goes. The store is one
//! for the process and holds one answer per kind for each thread that
//! asked (the UI thread and the generator's workers), so a thread never
//! evicts another's answer. Every bounds call, on any thread, first
//! drops each answer of every thread that names a released mesh, and a
//! new document (`world::new_world`) and a closed or replaced one
//! (`world::forget_closed_document`, #6629) do the same: a closed model's
//! mesh is freed at the next bounds call or when its document goes, also
//! when the thread that kept it is idle.
//! Provenance: our own memo over our own setup frame code.

use std::sync::{Arc, Mutex, Weak};

use flecs_ecs::prelude::{Entity, World};

use super::{alignment, bounds, compose, is_part};
use crate::geometry::{Aabb, Triangle, transform_point};
use crate::model;
use crate::schema::Location;

/// Which models a bounds answer covers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kept {
    /// Every model but the fixtures.
    Parts,
    /// Every model.
    Every,
    /// One entity (`entity_aabb_in`).
    One(Entity),
}

/// The inputs of one answer: per body, the facets, their length and
/// the pose bits.
type Key = Vec<(Weak<[Triangle]>, usize, [u64; 7])>;

struct Entry {
    thread: std::thread::ThreadId,
    kept: Kept,
    key: Key,
    aabb: Option<Aabb>,
}

static MEMO: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

#[cfg(test)]
thread_local! {
    static WALKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static ENTITY_WALKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn lock() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    MEMO.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn live(e: &Entry) -> bool {
    e.key.iter().all(|(w, ..)| w.strong_count() > 0)
}

/// Drop every kept answer that names a released mesh, so its allocation
/// is freed.
pub(crate) fn prune() {
    lock().retain(live);
}

fn pose_bits(loc: &Location) -> [u64; 7] {
    let [a, b, c, d] = loc.rot.map(f64::to_bits);
    [loc.pos.x.to_bits(), loc.pos.y.to_bits(), loc.pos.z.to_bits(), a, b, c, d]
}

fn same(a: &Key, b: &Key) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|((w, n, p), (v, m, q))| w.strong_count() > 0 && Weak::ptr_eq(w, v) && n == m && p == q)
}

/// The bounds of the models `keep` takes, in the frame of the setup
/// context `declared` (the parts aligned), kept as `kept`.
pub(super) fn models_aabb_in(world: &World, declared: Option<&str>, kept: Kept, keep: impl Fn(&Entity) -> bool) -> Option<Aabb> {
    let aligned = alignment(world, declared);
    let bodies: Vec<(Arc<[Triangle]>, Location)> = model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| keep(e))
        .filter_map(|(_, e)| {
            let tris = model::facets_of(world, &e)?;
            let loc = model::transform_of(world, &e).unwrap_or_default();
            Some((tris, aligned.filter(|_| is_part(world, &e)).map_or(loc, |a| compose(a, loc))))
        })
        .collect();
    aabb_memo(kept, &bodies)
}

/// One entity's bounds in a setup's frame, memoized under the `#5933` pointer + pose law.
pub(super) fn entity_aabb_in(world: &World, entity: &Entity, declared: Option<&str>) -> Option<Aabb> {
    let tris = model::facets_of(world, entity)?;
    let loc = model::transform_of(world, entity).unwrap_or_default();
    let loc = alignment(world, declared)
        .filter(|_| is_part(world, entity))
        .map_or(loc, |a| compose(a, loc));
    aabb_memo(Kept::One(*entity), &[(tris, loc)])
}

fn aabb_memo(kept: Kept, bodies: &[(Arc<[Triangle]>, Location)]) -> Option<Aabb> {
    let key: Key = bodies.iter().map(|(tris, loc)| (Arc::downgrade(tris), tris.len(), pose_bits(loc))).collect();
    let thread = std::thread::current().id();
    {
        let mut m = lock();
        m.retain(live);
        if let Some(e) = m.iter().find(|e| e.thread == thread && e.kept == kept && same(&e.key, &key)) {
            return e.aabb;
        }
    }
    let aabb = bounds(bodies.iter().flat_map(|(tris, loc)| {
        tris.iter().flat_map(move |t| [t.a, t.b, t.c].map(|p| transform_point(p, loc.pos, loc.rot)))
    }));
    #[cfg(test)]
    match kept {
        Kept::One(_) => ENTITY_WALKS.with(|w| w.set(w.get().saturating_add(1))),
        Kept::Parts | Kept::Every => WALKS.with(|w| w.set(w.get().saturating_add(1))),
    }
    let mut m = lock();
    m.retain(|e| !(e.thread == thread && e.kept == kept) && live(e));
    m.push(Entry { thread, kept, key, aabb });
    aabb
}

/// How many entity bounds walks ran on this thread (the counter pin).
#[cfg(test)]
pub(super) fn entity_walks() -> u64 {
    ENTITY_WALKS.with(std::cell::Cell::get)
}

/// How many bounds walks ran on this thread (the counter pin).
#[cfg(test)]
pub(super) fn walks() -> u64 {
    WALKS.with(std::cell::Cell::get)
}

/// Whether a kept answer names the allocation `w` points at.
pub(crate) fn holds(w: &Weak<[Triangle]>) -> bool {
    lock().iter().any(|e| e.key.iter().any(|(v, ..)| Weak::ptr_eq(v, w)))
}
