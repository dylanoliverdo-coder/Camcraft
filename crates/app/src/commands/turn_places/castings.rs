//! A stock that is made from a model (a casting) names that model, and not the part
//! in it (#9459, #9722). Here is which bodies are in it, and which stocks a body can
//! be the part of. A move is read at the two places of the body: one that comes into
//! the stock changes what the operation cuts, as one that leaves it does (#9754). A new
//! version is read in its two shapes, for the same reason (#9842).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::bodies::{Part, Stocks, is_workholding, part_in, parts_with_share, sources, standing_stocks, stock_at, tagged_now};
use super::in_block::{Moved, has_share, is_at_one_of, sinks, sinks_as_carried, sinks_in};
use super::tag::carried_turn;
use crate::commands::move_model::aligned_owner;
use crate::fixture_clash::place;
use crate::geometry::Triangle;
use crate::{model, setup};
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse};
use crate::stock::StockShape;

/// The model that a stock is made from.
pub(super) fn made_from(world: &World, stock: &str) -> Option<String> {
    match model::stock_def_of(world, &model::find_by_name(world, stock)?)? {
        StockShape::FromModel { source } => Some(source),
        _ => None,
    }
}

pub(super) fn shares(world: &World, body: &str, stock: &str, moved: Moved) -> bool {
    model::find_by_name(world, body).zip(model::find_by_name(world, stock)).is_some_and(|(e, block)| has_share(world, &e, stock, &block, moved))
}

/// Whether `body` is a vise or a plate that CamCraft made, and thus no part. The world has
/// that marker still when an import brings a new shape for it, but the new shape is steel
/// of the user: it can be the part (#9842).
fn holds_work(world: &World, body: &str, moved: Moved) -> bool {
    !matches!(moved, Moved::Shape(..)) && is_workholding(world, body)
}

/// Whether the solid of the fixture `body` is in the block `stock`. A casting (a
/// stock that is made from a different model) counts too: a soft jaw that one setup
/// cuts out of it is no fixture there, so no other check holds the old program
/// (#9459).
pub(super) fn sunk(world: &World, body: &str, stock: &str, moved: Moved) -> bool {
    let found = model::find_by_name(world, body).zip(model::find_by_name(world, stock));
    found.is_some_and(|(e, block)| made_from(world, stock).is_none_or(|source| source != body) && !holds_work(world, body, moved) && sinks_in(world, &e, stock, &block, moved))
}

/// [`sunk`], and the same for the block as the setup of the operation takes it from
/// another setup (#9754).
pub(super) fn sunk_for(world: &World, op: &Operation, body: &str, stock: &str, moved: Moved) -> bool {
    sunk(world, body, stock, moved) || sunk_as_carried(world, op, body, stock, moved)
}

fn sunk_as_carried(world: &World, op: &Operation, body: &str, stock: &str, moved: Moved) -> bool {
    let found = model::find_by_name(world, body).zip(model::find_by_name(world, stock)).filter(|_| tagged_now(world, body));
    found.is_some_and(|(e, block)| {
        made_from(world, stock).is_none_or(|source| source != body) && !holds_work(world, body, moved) && sinks_as_carried(world, op.setup.as_deref(), &e, stock, &block, moved)
    })
}

/// Whether the fixture `body` is in a stock that the operation takes from another setup,
/// as it is now or after the change `to`.
pub(super) fn in_carried_stock(world: &World, op: &Operation, body: &str, to: Moved) -> bool {
    sources(world, op, Stocks::All).iter().any(|stock| both(to).any(|moved| sunk_as_carried(world, op, body, stock, moved)))
}

/// Whether one of the `solids` of the fixture `body`, as they stand in the document, is in a
/// stock that the operation cuts. No setup turns a fixture, so each solid is read where it
/// stands, and against the block as the setup of the operation takes it from another one.
/// The body does not need to be in the world: an import can bring it (#10018).
pub(super) fn cuts_solid(world: &World, op: &Operation, body: &str, solids: &[Vec<Triangle>]) -> bool {
    is_in_one(world, op, &sources(world, op, Stocks::All), body, solids)
}

/// [`cuts_solid`] for an operation that has its places on another body: it cuts the stock of
/// its setup all the same (#10060). An operation on `body` itself cuts it on purpose.
pub(super) fn cuts_solid_round_part(world: &World, op: &Operation, body: &str, solids: &[Vec<Triangle>]) -> bool {
    let (own, second) = standing_stocks(world, op.setup.as_deref());
    let stocks: Vec<_> = std::iter::once(own).chain(second).collect();
    sources(world, op, Stocks::All).iter().any(|n| n != body) && is_in_one(world, op, &stocks, body, solids)
}

/// [`cuts_solid_round_part`] for an operation of another setup than `tag`, the one of the
/// fixture `body`. The gouge check reads no fixture, and the strike check of a setup reads the
/// fixtures of that setup only, so no check reads the body there (#10111).
pub(super) fn cuts_unread(world: &World, op: &Operation, body: &str, tag: Option<&str>, solids: &[Vec<Triangle>]) -> bool {
    !solids.is_empty() && setup::effective(world, op.setup.as_deref()) != setup::effective(world, tag) && cuts_solid_round_part(world, op, body, solids)
}

fn is_in_one(world: &World, op: &Operation, stocks: &[String], body: &str, solids: &[Vec<Triangle>]) -> bool {
    stocks.iter().any(|name| {
        if stock_at(world, name).is_none() || made_from(world, name).is_some_and(|source| source == body) {
            return false;
        }
        let Some(block) = model::find_by_name(world, name).and_then(|stock| model::world_facets(world, &stock)) else { return false };
        let turns = std::iter::once(Location::default()).chain(carried_turn(world, op.setup.as_deref(), name));
        turns.into_iter().any(|turn| solids.iter().any(|solid| sinks(&solid.iter().map(|t| place(*t, turn)).collect::<Vec<_>>(), &block)))
    })
}

/// The bodies in the castings under the operation, without the castings. A stock that
/// is made from a model names that model, and not the part in it (#9722): a body with
/// a tag counts as in [`sunk`], and one without a tag when it has a share of the stock,
/// as in [`super::bodies::places_from`]. A stock that is made from a fixture is the jaw
/// that is cut, so a part without a tag in it says nothing. `moved` says how a casting
/// goes with the model that it is made from.
pub(super) fn in_castings(world: &World, op: &Operation, read: Stocks, moved: impl Fn(&str) -> Moved<'static>) -> Vec<String> {
    let castings: Vec<_> = sources(world, op, read).into_iter().filter_map(|n| made_from(world, &n).map(|source| (n, source))).collect();
    if castings.is_empty() {
        return Vec::new();
    }
    let is_in = |name: &str, tagged: bool| {
        castings.iter().any(|(stock, source)| {
            source != name && if tagged { sunk_for(world, op, name, stock, moved(source)) } else { !tagged_now(world, source) && shares(world, name, stock, moved(source)) }
        })
    };
    model::model_entities(world).into_iter().filter(|(n, e)| is_in(n, model::is_fixture(world, e))).map(|(n, _)| n).collect()
}

/// Whether the operation goes along with `body` on a stock that is made from it, and
/// another body stays that is in that stock before the `step` in the document or
/// after it: the places can belong to that one.
pub(super) fn leaves_one_behind(world: &World, op: &Operation, body: &str, step: Location) -> bool {
    let after = |source: &str| if source == body { Moved::Block(step) } else { Moved::Nothing };
    sources(world, op, Stocks::All).iter().any(|n| made_from(world, n).is_some_and(|source| source == body))
        && (!in_castings(world, op, Stocks::All, |_| Moved::Nothing).is_empty() || !in_castings(world, op, Stocks::All, after).is_empty())
}

/// Whether a casting under the operation is on a fixture when its setup holds the part
/// by `turn`: the fixture stands still. A body without a tag turns with the casting. A
/// stock that is made from a fixture does not turn. The setup can have the casting
/// itself, or take it from another setup.
pub(super) fn turns_onto(world: &World, op: &Operation, turn: Location) -> bool {
    let turns = |stock: &String| made_from(world, stock).is_some_and(|source| !tagged_now(world, &source));
    let castings: Vec<_> = sources(world, op, Stocks::All).into_iter().filter(turns).collect();
    let mut bodies = model::model_entities(world).into_iter().filter(|(n, e)| !castings.is_empty() && model::is_fixture(world, e) && !is_workholding(world, n));
    bodies.any(|(_, body)| {
        castings.iter().any(|name| {
            let held = aligned_owner(world, name).unwrap_or_default();
            model::find_by_name(world, name).is_some_and(|stock| is_at_one_of(world, &body, vec![compose(held, inverse(turn))], &stock, sinks))
        })
    })
}

/// The stocks that the fixture `body` can be the part of, as it is now and after the
/// change `to`. A vise or a clamp that stands round the block or against it is the part
/// of none while a part without a tag lies in the stock. A solid that is in the block
/// can be the part also then: a second body in a box does not show that it is what is
/// cut (#8952). A casting names the model that it is made from, and not the part in it
/// ([`sunk`]).
pub(super) fn stocks_of(world: &World, body: &str, to: Moved) -> Vec<String> {
    stocks_where(world, |name| {
        matches!(part_in(world, name), Part::Unknown(list) if list.iter().any(|n| n == body))
            || both(to).any(|moved| sunk(world, body, name, moved))
    })
}

/// The stocks that name no part, and that `body`, which has no tag, can be the
/// part of (#8906), as it is now and after the change `to`: a block with several
/// bodies. `MoveModel` does not move such a block, so the places on it stay behind. A
/// body away from the block is not its part while a different one is there. A casting
/// names the model that it is made from, so each other body with a share of it can be
/// the part (#9722).
pub(super) fn unnamed_stocks(world: &World, body: &str, to: Moved) -> Vec<String> {
    let has_share = |name: &str| shares_in_one(world, body, name, to);
    stocks_where(world, |name| match part_in(world, name) {
        Part::One(_) => made_from(world, name).is_some_and(|source| source != body) && has_share(name),
        Part::Unknown(list) if !list.is_empty() => list.iter().any(|n| n == body),
        Part::Unknown(_) => has_share(name) || parts_with_share(world, name).is_empty(),
    })
}

/// Whether the body has a share of the block as it is now or after the change `to`.
pub(super) fn shares_in_one(world: &World, body: &str, stock: &str, to: Moved) -> bool {
    both(to).any(|moved| shares(world, body, stock, moved))
}

/// The body as it is now, then after the change `to`.
fn both(to: Moved) -> impl Iterator<Item = Moved> {
    std::iter::once(Moved::Nothing).chain((!matches!(to, Moved::Nothing)).then_some(to))
}

fn stocks_where(world: &World, can_be: impl Fn(&str) -> bool) -> Vec<String> {
    let stocks = model::named_entities(world).into_iter().filter(|(_, e)| model::stock_def_of(world, e).is_some());
    stocks.map(|(name, _)| name).filter(|name| can_be(name)).collect()
}
