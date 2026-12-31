//! #8877: a setup that takes the block of the setup before it turns the block
//! with the part (`setup_relative::transform_between`), and a fixture stands
//! still. An operation on the stock of a fixture keeps its places, so it can
//! come to stand beside the block that it cuts: then the user is asked. A turn or
//! a link can also give the setup another block: the same question. So can the
//! delete of the setup before it.
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::bodies::{Stocks, naming_sources, stock_at};
use super::tag::turn_with_setup;
use super::{Changes, CommandError, Frame};
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse, stored};
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;
use crate::{setup, setup_relative};

/// A setup that gets this link to another one, or that loses its link.
pub(in crate::commands) type Link = (String, Option<String>);

/// What one command changes in the setups. It is not in the world yet.
#[derive(Default)]
pub(in crate::commands) struct Next {
    /// How each setup that turns holds the part then, the one that the user
    /// names first. Each other setup holds it as it does now.
    pub(in crate::commands) turned: Vec<(String, Option<Location>)>,
    /// A setup that is linked to the setup before it takes the block from there,
    /// also where the two hold the part alike (`setup_stock::implicit`).
    pub(in crate::commands) link: Option<Link>,
    /// The setup that goes away. The setup after it then stands behind another
    /// one, or is the first.
    pub(in crate::commands) gone: Option<String>,
}

impl Next {
    pub(super) fn held(&self, world: &World, name: &str) -> Option<Location> {
        self.turned.iter().find(|(n, _)| n == name).map_or_else(|| stored(world, name), |(_, a)| *a)
    }

    fn relative_to(&self, world: &World, name: &str) -> Option<String> {
        self.link.as_ref().filter(|(n, _)| n == name).map_or_else(|| setup_relative::relative_to(world, name), |(_, to)| to.clone())
    }

    /// The setup before `name` (`setup_stock::previous`), past the one that goes.
    fn previous(&self, world: &World, name: &str) -> Option<String> {
        let before = setup_stock::previous(world, name)?;
        if self.gone.as_ref() == Some(&before) { setup_stock::previous(world, &before) } else { Some(before) }
    }
}

impl Changes {
    /// A link or an unlink that turns no setup. It carries no place, but it can
    /// give a setup another block.
    pub(in crate::commands) fn link(world: &World, name: &str, to: Option<&str>) -> Result<Self, CommandError> {
        let next = Next { link: Some((name.to_owned(), to.map(str::to_owned))), ..Next::default() };
        Self::block(world, &next)
    }

    /// The delete of a setup, which turns no setup either.
    pub(in crate::commands) fn without(world: &World, name: &str) -> Result<Self, CommandError> {
        Self::block(world, &Next { gone: Some(name.to_owned()), ..Next::default() })
    }

    fn block(world: &World, next: &Next) -> Result<Self, CommandError> {
        Self::collect(world, Vec::new(), |_| Ok(None), |op| block_changes(world, op, next), false)
    }
}

/// How the block that a setup cuts stands there, against the block in the setup
/// that has it. A block of its own is not turned.
///
/// The walk is the one of `setup_stock::walk_carried_origin`, which reads only
/// the world as it is: a turn, a link or a delete can also make a setup take the
/// block, or leave it.
pub(super) fn turn_in(world: &World, declared: Option<&str>, next: &Next) -> Location {
    origin_in(world, declared, next).map_or_else(Location::default, |(_, turn)| turn)
}

/// The setup that has the block, with the turn of [`turn_in`].
pub(super) fn origin_in(world: &World, declared: Option<&str>, next: &Next) -> Option<(String, Location)> {
    let target = setup::effective(world, declared)?;
    let mut origin = target.clone();
    for _ in setup::names(world) {
        let Some(before) = next.previous(world, &origin) else { break };
        let carries = match setup_stock::stored(world, &origin) {
            Some(pick) => pick == StockSource::FromPrevious,
            None => next.relative_to(world, &origin).as_ref() == Some(&before) || !setup_relative::same(next.held(world, &before), next.held(world, &origin)),
        };
        if !carries {
            break;
        }
        origin = before;
    }
    let turn = compose(next.held(world, &target).unwrap_or_default(), inverse(next.held(world, &origin).unwrap_or_default()));
    Some((origin, turn))
}

/// Whether a turn of setups asks for a check of the operation, in the step of
/// the setup `name`. The step of the first one answers also for each setup that
/// stands still: it can take its block from one that turns.
pub(super) fn asks(world: &World, op: &Operation, name: &str, next: &Next) -> bool {
    answers(world, op, name, next) && block_changes(world, op, next)
}

/// Whether the step of the setup `name` answers for the operation ([`asks`]).
pub(super) fn answers(world: &World, op: &Operation, name: &str, next: &Next) -> bool {
    let declared = op.setup.as_deref();
    let first = next.turned.first().is_some_and(|(n, _)| n == name);
    let still = || !next.turned.iter().any(|(n, _)| setup::belongs(world, declared, n));
    setup::belongs(world, declared, name) || first && still()
}

/// Whether the change turns the block under the operation, or puts another one
/// there, and a fixture that the operation can cut stands still.
fn block_changes(world: &World, op: &Operation, next: &Next) -> bool {
    let declared = op.setup.as_deref();
    let (Some((from, before)), Some((to, after))) = (origin_in(world, declared, &Next::default()), origin_in(world, declared, next)) else { return false };
    turns_under(world, op, before, after, false) || another(world, &from, &to, next) && on_block_of_fixture(world, op, false)
}

/// Whether the setup `to` has another block than the setup `from`. An equal
/// block at the same place is the same one, as at a paste (`Lay::differs`). A
/// block that names no model can follow the part when its setup turns, so an
/// equal one says nothing then.
fn another(world: &World, from: &str, to: &str, next: &Next) -> bool {
    let block = |name: &str| stock_at(world, &setup::stock_entity_name(world, Some(name)));
    let follows = |name: &str| next.turned.iter().any(|(n, _)| n == name) && block(name).is_some_and(|(shape, _)| !matches!(shape, StockShape::FromModel { .. }));
    from != to && (block(from) != block(to) || follows(from) || follows(to))
}

/// Whether the block under the operation stood `before` in a different way than
/// `after`, while a fixture that the operation can cut stands still. With a part
/// in one of its two stocks too, the places can stay as well. The turn can take the
/// block off the fixture: then only the copy of the operation knows that it `had` one.
pub(super) fn turns_under(world: &World, op: &Operation, before: Location, after: Location, had: bool) -> bool {
    !setup_relative::same(Some(before), Some(after)) && on_block_of_fixture(world, op, had)
}

/// Whether the operation is on a block, and a fixture that it can cut stands still. A
/// DXF profile lies on the stock of its setup, over the block (#9767).
fn on_block_of_fixture(world: &World, op: &Operation, had: bool) -> bool {
    Frame::of(world, op) != Frame::Document
        && (had || turn_with_setup(world, op).1)
        && naming_sources(world, op, Stocks::All).iter().any(|n| stock_at(world, n).is_some())
}
