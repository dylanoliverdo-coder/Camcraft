//! #10144: the stock comes round a fixture that stands still. [`super::castings::cuts_unread`]
//! reads a fixture that comes into the stock; here the stock moves, turns or gets another
//! shape. The gouge check reads no fixture, and the strike check of a setup reads the
//! fixtures of that setup only. So a step that puts the stock round a fixture of another setup
//! asks each operation that cuts this stock, also when its places are on the part. The stock is
//! read as the step leaves it, as the fixture is there (#10111).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::block::{Next, answers, origin_in};
use super::bodies::{Stocks, is_workholding, sources, standing_stocks};
use super::castings::made_from;
use super::in_block::{Moved, sinks};
use super::tag::carried_turn;
use super::version::tag_of;
use crate::fixture_clash::place;
use crate::geometry::Triangle;
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse};
use crate::{model, setup};

/// A stock that a step changes: its name, and its solid after the step, as the setup that has
/// the stock holds it.
pub(in crate::commands) type Left = (String, Vec<Triangle>);

/// The stocks that are made from the body `name`, when it gets the shape `new`. The update
/// writes the shape into each of them and moves none.
pub(super) fn reshaped(world: &World, name: &str, new: Moved) -> Vec<Left> {
    let Moved::Shape(tris, _) = new else { return Vec::new() };
    let copies = model::named_entities(world).into_iter().filter(|(stock, _)| made_from(world, stock).is_some_and(|source| source == name));
    copies.map(|(stock, e)| {
        let at = model::transform_of(world, &e).unwrap_or_default();
        (stock, tris.iter().map(|t| place(*t, at)).collect())
    })
    .collect()
}

/// Whether one of the stocks that the step changes is under the operation, with a fixture of
/// another setup in it then.
pub(super) fn comes_round(world: &World, op: &Operation, left: &[Left]) -> bool {
    if left.is_empty() {
        return false;
    }
    let declared = op.setup.as_deref();
    let (own, second) = standing_stocks(world, declared);
    let under = left.iter().filter(|(name, _)| *name == own || second.as_ref() == Some(name));
    under.into_iter().any(|stock| holds_unread(world, op, stock, carried_turn(world, declared, &stock.0).unwrap_or_default()))
}

/// The same for a turn of setups, in the step of the setup `name`. `left` has the stock of each
/// setup that turns, after the turn, when that goes along. A setup can take the block of the
/// setup before it, or begin to take it by the turn: then the block turns with the setup, and
/// the fixture stands still. The setup that has the block can also turn alone, below this one.
pub(super) fn turns_round(world: &World, op: &Operation, name: &str, next: &Next, left: &[Left]) -> bool {
    let declared = op.setup.as_deref();
    if !answers(world, op, name, next) {
        return false;
    }
    let (Some((from, _)), Some((to, _)), Some(target)) = (origin_in(world, declared, &Next::default()), origin_in(world, declared, next), setup::effective(world, declared)) else { return false };
    let stock = setup::stock_entity_name(world, Some(&to));
    let left = left.iter().find(|(name, _)| *name == stock);
    let turns = |setup: &str| next.turned.iter().any(|(n, _)| n == setup);
    // The same block as before: one of its own that stands still in the setup, or a casting
    // that turns with the part below a setup that does not turn. A box is fitted again, or it
    // stays in the axes of its setup: then a setup after it gets another block.
    let same = if to == target {
        left.is_none()
    } else {
        !turns(&target) && (!turns(&to) || left.is_some() && made_from(world, &stock).is_some())
    };
    if from == to && same {
        return false;
    }
    let block = match left {
        Some((_, solid)) => solid.clone(),
        None => match model::find_by_name(world, &stock).and_then(|e| model::world_facets(world, &e)) {
            Some(solid) => solid.to_vec(),
            None => return false,
        },
    };
    // The block is in the axes of its setup, as that one holds the part after the turn.
    let pose = if to == target { Location::default() } else { compose(next.held(world, &to).unwrap_or_default(), inverse(next.held(world, &target).unwrap_or_default())) };
    holds_unread(world, op, &(stock, block), pose)
}

/// Whether the solid of a fixture of another setup than that of the operation is in the stock.
/// `turn` puts the fixture, which stands in the setup of the operation, into the setup that has
/// the stock. A vise or a plate of CamCraft is no part. An operation on the fixture itself, or
/// on a stock that is made from it, cuts it on purpose.
fn holds_unread(world: &World, op: &Operation, (stock, block): &Left, turn: Location) -> bool {
    let (from, source) = (sources(world, op, Stocks::All), made_from(world, stock));
    let here = setup::effective(world, op.setup.as_deref());
    model::model_entities(world).into_iter().any(|(name, e)| {
        model::is_fixture(world, &e)
            && setup::effective(world, tag_of(world, &e).as_deref()) != here
            && source.as_ref() != Some(&name)
            && from.iter().any(|n| *n != name)
            && !is_workholding(world, &name)
            && model::world_facets(world, &e).is_some_and(|solid| sinks(&solid.iter().map(|t| place(*t, turn)).collect::<Vec<_>>(), block))
    })
}
