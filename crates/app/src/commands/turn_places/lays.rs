//! How each body and each drawing lies that the source of a page names. Each one
//! can move by itself, so one pose for all of them says nothing (#9569).
//! Provenance: our own setup frame laws.

use flecs_ecs::prelude::World;

use super::bodies::{Part, Stocks, can_cut};
use super::frame::{plane_pose, upright_pose};
use super::source_profiles;
use crate::model;
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lay {
    /// Empty: a stock in which no body lies. Only its setup turns it.
    pub(super) name: String,
    /// The two frames that a place can be in. `None`: a drawing with no face to
    /// lie on.
    pub(super) upright: Option<Location>,
    plane: Location,
    pub(super) there: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lays(Vec<Lay>);

impl Lays {
    pub(super) fn of(world: &World, op: &Operation, part: &Part) -> Self {
        let mut names = match part {
            Part::One(name) => vec![name.clone()],
            // A drawing lies on a stock, and the bodies in it are no source.
            Part::Unknown(_) if !source_profiles(world, &op.src).is_empty() => super::bodies::picked(op),
            Part::Unknown(_) => can_cut(world, op, Stocks::Own),
        };
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            names.push(String::new());
        }
        Self::named(world, op, part, names)
    }

    fn named(world: &World, op: &Operation, part: &Part, names: Vec<String>) -> Self {
        Self(names.into_iter().map(|name| {
            let one = if name.is_empty() { part.clone() } else { Part::One(name.clone()) };
            let there = name.is_empty() || model::find_by_name(world, &name).is_some();
            Lay { upright: upright_pose(world, op, &one), plane: plane_pose(world, &one), there, name }
        }).collect())
    }

    /// The same bodies as they lie now.
    pub(super) fn now(&self, world: &World, op: &Operation, part: &Part) -> Self {
        Self::named(world, op, part, self.names())
    }

    pub(super) fn names(&self) -> Vec<String> {
        self.0.iter().map(|l| l.name.clone()).collect()
    }

    pub(super) fn get(&self, name: &str) -> Option<&Lay> {
        self.0.iter().find(|l| l.name == name)
    }

    /// The move of one body. `None`: it is gone, or it has no face to lie on.
    pub(super) fn step(&self, now: &Self, name: &str, tilted: bool) -> Option<Location> {
        let pose = |lays: &Self| lays.get(name).filter(|l| l.there).and_then(|l| if tilted { Some(l.plane) } else { l.upright });
        let (from, to) = (pose(self)?, pose(now)?);
        Some(if from == to { Location::default() } else { compose(to, inverse(from)) })
    }

    /// The one move that all of these bodies made.
    pub(super) fn together(&self, now: &Self, names: &[String], tilted: bool) -> Option<Location> {
        let first = self.step(now, names.first()?, tilted)?;
        names.iter().all(|n| self.step(now, n, tilted).is_some_and(|d| near(d, first))).then_some(first)
    }
}

/// Equal but for the hair of two calculations.
fn near(a: Location, b: Location) -> bool {
    let turn: f64 = a.rot.iter().zip(b.rot).map(|(a, b)| a * b).sum();
    (a.pos.x - b.pos.x).hypot(a.pos.y - b.pos.y).hypot(a.pos.z - b.pos.z) <= 1e-6 && turn.abs() >= 1.0 - 1e-12
}
