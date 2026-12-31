//! The machined stocks that a fit read last (#8305). A window asks for it at
//! each edit of a setup that has no operation yet, and the program ahead has
//! not changed then: the sweep is not run again.
//! Provenance: our own design, the content-keyed memo of `rest::carried_cache`.
//!
//! - **Keyed by everything the sweep reads**: the engine, every setup from
//!   the first block to this one (its record and its stock), and every
//!   operation ahead with its record, its tool and both path signatures. An
//!   input with no signature is never kept.
//! - **With the piece that has the part**: the parts, their places and their
//!   very meshes are in the key too.
//! - **Bounded, freed with the document** ([`CAP`], [`clear`]).

use std::cell::RefCell;
use std::hash::Hasher;
use std::sync::Arc;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use crate::active_program::OpList;
use super::piece::Read;
use crate::stock_sim::Body;
use crate::geometry::Triangle;
use crate::{model, setup};

/// How many stocks are kept: one for each later setup of a usual job.
const CAP: usize = 4;

thread_local! {
    static LAST: RefCell<Vec<(Key, Read)>> = const { RefCell::new(Vec::new()) };
    static BODIES: RefCell<Vec<(BodyKey, Arc<Body>)>> = const { RefCell::new(Vec::new()) };
}

/// The sum of a stock, the bits of the radius that sizes its grid, and [`super::begins::Start::whole`].
pub(super) type BodyKey = (u64, u64, bool);

/// Drop the kept stock (a document replaced or a new world made).
pub fn clear() {
    LAST.with(|l| l.borrow_mut().clear());
    BODIES.with(|l| l.borrow_mut().clear());
}

/// The meshes of the models in a document, the same ones only when they are the
/// very same data. They are held, so that no other mesh takes their place.
#[derive(Clone)]
pub(crate) struct Meshes(Vec<Arc<[Triangle]>>);

impl Meshes {
    /// Of every model, the fixtures too.
    pub(crate) fn of(world: &World) -> Self {
        Self::those(world, |_| true)
    }

    pub(crate) fn has(&self, w: &std::sync::Weak<[Triangle]>) -> bool {
        self.0.iter().any(|m| std::ptr::addr_eq(Arc::as_ptr(m), w.as_ptr()))
    }

    fn those(world: &World, of: impl Fn(&Entity) -> bool) -> Self {
        Self(model::model_entities(world).into_iter().filter(|(_, e)| of(e)).filter_map(|(_, e)| model::facets_of(world, &e)).collect())
    }
}

impl PartialEq for Meshes {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

/// Everything that the piece with the part was read from.
#[derive(Clone, PartialEq)]
pub(super) struct Key(u64, Meshes);

impl Key {
    pub(super) fn of(world: &World, origin: &str, name: &str, ops: &OpList) -> Option<Self> {
        let mut h = std::hash::DefaultHasher::new();
        h.write_u64(sum(world, origin, name, ops)?);
        h.write_u64(machines(world, origin, name));
        // The parts only: a vise that moves leaves the stock as it is.
        let part = |e: &Entity| crate::setup_align::is_part(world, e);
        for (n, e) in model::model_entities(world).into_iter().filter(|(_, e)| part(e)) {
            h.write(format!("{n:?} {:?}", model::transform_of(world, &e)).as_bytes());
        }
        Some(Self(h.finish(), Meshes::those(world, part)))
    }

    /// The same on a grid for the radius `finest`, and from a start that is the block itself (`whole`).
    pub(super) fn on(self, finest: f64, whole: bool) -> Self {
        Self(self.0 ^ finest.to_bits().rotate_left(17) ^ u64::from(whole), self.1)
    }
}

/// The machines of the setups from `origin` to `name`. A setup with none of its own has the one of the document,
/// and the stock does not go from one machine to another. Not in [`sum`]: projects keep that number.
pub(super) fn machines(world: &World, origin: &str, name: &str) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    let order = setup::names(world);
    let span = setup::rank(&order, Some(origin))..=setup::rank(&order, Some(name));
    for s in order.get(span).into_iter().flatten() {
        h.write(format!("{:?}", crate::setup_mount::machine_of(world, Some(s))).as_bytes());
    }
    h.finish()
}

/// The sum of the stock that `ops` leave for `name`, from setup `origin` on.
pub(super) fn sum(world: &World, origin: &str, name: &str, ops: &OpList) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    h.write(format!("{:?}", crate::stock_sim::carry_engine()).as_bytes());
    let order = setup::names(world);
    let span = setup::rank(&order, Some(origin))..=setup::rank(&order, Some(name));
    for s in order.get(span)? {
        h.write(format!("{s:?} {:?}", setup::def_of(world, s)).as_bytes());
        crate::operation::write_setup_stock(world, Some(s), &mut h)?;
    }
    for (n, e) in ops {
        let op = model::operation_of(world, e)?;
        let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
        h.write(format!("{n:?} {op:?} {tool:?}").as_bytes());
        let sigs = e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| (t.path_sig(), t.pose_sig()))?;
        h.write_u64(sigs.0);
        h.write_u64(sigs.1);
    }
    Some(h.finish())
}

/// The stock kept under `key`, or `read`'s, kept for the next call. A stock that
/// is not known is read again: what it waits for is not all in the key.
pub(super) fn or_read(key: Option<Key>, read: impl FnOnce() -> Result<Read, String>) -> Result<Read, String> {
    let kept = key.as_ref().and_then(|key| LAST.with(|l| l.borrow().iter().find(|(k, _)| k == key).map(|(_, h)| h.clone())));
    if let Some(h) = kept {
        return Ok(h);
    }
    let h = read()?;
    if let Some(k) = key {
        LAST.with(|l| {
            let mut l = l.borrow_mut();
            l.insert(0, (k, h.clone()));
            l.truncate(CAP);
        });
    }
    Ok(h)
}

/// The body kept under `key`, or `read`'s.
pub(super) fn body_or(key: Option<BodyKey>, read: impl FnOnce() -> Result<Option<Arc<Body>>, String>) -> Result<Option<Arc<Body>>, String> {
    let kept = key.and_then(|key| BODIES.with(|l| l.borrow().iter().find(|(k, _)| *k == key).map(|(_, b)| Arc::clone(b))));
    if kept.is_some() {
        return Ok(kept);
    }
    let body = read()?;
    if let (Some(key), Some(body)) = (key, &body) {
        BODIES.with(|l| {
            let mut l = l.borrow_mut();
            l.insert(0, (key, Arc::clone(body)));
            l.truncate(CAP);
        });
    }
    Ok(body)
}
