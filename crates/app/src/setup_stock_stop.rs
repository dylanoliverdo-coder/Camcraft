//! #9181: a setup that cuts nothing is not a stop when its machine differs.
//!
//! A probe, or a suppressed operation with no path, does not hold the
//! stock of another machine. The carry asks the setup before that one.
//! A live cut, also one that the simulation leaves out (a torch, a wire, a
//! jet, a laser), a suppressed one with a path on record, or a setup on the
//! same machine still stops the walk: a turn and an old copy stay where they are.
//!
//! The stock walk ([`super::carry_refusal`]), the program simulation
//! (`stock_sim::route`, `carry::entry`) and the rest chain ask this one module,
//! so they pass the same setups.
//! Provenance: our own design.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::{StockSource, between, effective, previous};
use crate::model;
use crate::setup;
use crate::stock_sim::{self, Cut};

/// The nearest setup before `name` that the stock stops at.
#[must_use]
pub(crate) fn stop_before(world: &World, name: &str) -> Option<String> {
    let limit = setup::names(world).len().max(1);
    let mut prev = previous(world, name)?;
    for _ in 0..limit {
        if !passes(world, &prev, name) {
            return Some(prev);
        }
        prev = previous(world, &prev)?;
    }
    None
}

/// [`between`] for a step of the stock from `from` into `to`. A setup that takes
/// its stock over from a passed setup takes it from the stop, also when it is
/// back in the hold of that stop: the implicit rule would call that a clip.
#[must_use]
pub(crate) fn entering(world: &World, from: &str, to: &str) -> StockSource {
    let direct = between(world, from, to);
    let past = direct == StockSource::Own
        && previous(world, to).is_some_and(|p| p != from)
        && effective(world, to) == Some(StockSource::FromPrevious)
        && stop_before(world, to).as_deref() == Some(from);
    if past { StockSource::FromPrevious } else { direct }
}

/// The setups from `from` to `to`, the two included, without the ones that the
/// stock passes. `None` when `from` is not before `to`.
#[must_use]
pub(crate) fn way(world: &World, from: &str, to: &str) -> Option<Vec<String>> {
    let names = setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let (first, mut here) = at(from).zip(at(to)).filter(|(a, b)| a < b)?;
    let mut way = vec![to.to_owned()];
    while here > first {
        let stop = (effective(world, &names[here]) == Some(StockSource::FromPrevious))
            .then(|| stop_before(world, &names[here]))
            .flatten();
        here = stop.and_then(|s| at(&s)).filter(|i| (first..here).contains(i)).unwrap_or(here - 1);
        way.push(names[here].clone());
    }
    way.reverse();
    Some(way)
}

/// A setup the stock passes: it takes what the one before it leaves,
/// nothing in it cuts, and it mounts a different machine from `consumer`.
/// The machines are compared first: a job on one machine never reads its paths.
pub(crate) fn passes(world: &World, name: &str, consumer: &str) -> bool {
    use crate::setup_mount::machine_of;
    effective(world, name) == Some(StockSource::FromPrevious)
        && machine_of(world, Some(name)) != machine_of(world, Some(consumer))
        && !counts(world, name)
}

/// A cut, including one the simulation leaves out (`Cut::NotCounted`: a
/// torch, a wire, a jet, a laser). A probe (`Cut::Nothing`) does not
/// count. A suppressed operation counts only with a path, whatever credit its
/// tool gets (`rest::credit`).
fn counts(world: &World, name: &str) -> bool {
    setup::operation_order(world).into_iter().any(|(_, e)| {
        let Some(op) = model::operation_of(world, &e) else { return false };
        setup::effective(world, op.setup.as_deref()).as_deref() == Some(name)
            && stock_sim::cut_of(world, &op) != Cut::Nothing
            && (!op.suppressed
                || e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| !t.path.moves.is_empty()).unwrap_or(false))
    })
}
