//! What an operation could cut when it was copied, and where each body lay: the paste
//! compares it with the document of then (#8877, #9754). A body can come under the
//! operation by a move, by a tag or by a new version of its shape (#9842).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::bodies::{Part, Stocks, can_cut, in_carried_box, sources, stock_at, tagged_now};
use super::castings::{in_castings, sunk_for};
use super::in_block::{Moved, lies_in};
use super::shapes::shape_of;
use crate::model;
use crate::schema::{Location, Operation};
use crate::setup_align::alignment;
use crate::stock::StockShape;

/// The bodies that an operation can cut, and where each one lay at the copy. A
/// body that lies elsewhere at the paste asks, with a tag or without one: no
/// place of the operation is read, so none can be forgotten.
#[derive(Clone)]
pub(super) struct Lay {
    read: Stocks,
    bodies: Vec<(String, Option<Location>)>,
    /// The stocks that the operation cuts, as they were: another setup gives
    /// another one, and a stock can change in its setup.
    stocks: Vec<StockNow>,
    /// The bodies that are in these stocks.
    held: Vec<String>,
    /// The other bodies whose move asks, and where each one lay: the tagged ones
    /// of [`super::castings::stocks_of`], those in the carried box ([`super::bodies::cuts_unnamed`]) and those in a
    /// casting ([`in_castings`]).
    others: Vec<(String, Option<Location>)>,
    /// Where each body of the document lay, and whether it had a tag: one that was away
    /// from the stock can be in it at the paste (#9754).
    all: Vec<((String, Option<Location>), bool)>,
    /// The shape of each body of the document: a new version can bring one into the stock,
    /// or take one out of it, with no move (#9842).
    shapes: Vec<(String, Option<u64>)>,
    /// Those of `bodies` and `others` with a tag, and whether the setup held the
    /// part turned.
    tagged: Vec<String>,
    turned: bool,
    /// The fixtures with a share of these stocks: the operation can cut one that
    /// has no tag at the paste.
    beside: Vec<String>,
}

/// A stock by its name, its shape and its place.
type StockNow = (String, StockShape, Location);

impl Lay {
    /// A second stock can hide what changed at the first one. So the stock of the setup
    /// is read by itself too: the carried stock adds a question, and takes none (#9767).
    pub(super) fn each(world: &World, op: &Operation) -> [Self; 2] {
        [Stocks::Own, Stocks::All].map(|read| Self::of(world, op, read))
    }

    fn of(world: &World, op: &Operation, read: Stocks) -> Self {
        let names = can_cut(world, op, read);
        let stocks: Vec<_> = sources(world, op, read).into_iter().filter_map(|n| { let (shape, at) = stock_at(world, &n)?; Some((n, shape, at)) }).collect();
        let held = names.iter().filter(|n| in_stocks(world, n, &stocks)).cloned().collect();
        let at = |n: String| { let at = lies(world, &n); (n, at) };
        let fixtures: Vec<_> = model::model_entities(world).into_iter().filter(|(_, e)| model::is_fixture(world, e)).map(|(n, _)| n).collect();
        let mut others: Vec<_> = fixtures.iter().filter(|n| stocks.iter().any(|(stock, ..)| sunk_for(world, op, n, stock, Moved::Nothing))).cloned().map(at).collect();
        let castings = in_castings(world, op, read, |_| Moved::Nothing).into_iter().filter(|n| !tagged_now(world, n));
        others.extend(in_carried_box(world, op).into_iter().chain(castings).map(at));
        let bodies: Vec<_> = names.into_iter().map(at).collect();
        let tagged = bodies.iter().chain(&others).map(|(n, _)| n).filter(|n| tagged_now(world, n)).cloned().collect();
        let turned = alignment(world, op.setup.as_deref()).is_some();
        let beside = fixtures.into_iter().filter(|n| stocks.iter().any(|(stock, ..)| super::tag::has_share(world, n, stock))).collect();
        let all = model::model_entities(world).into_iter().map(|(n, _)| { let tag = tagged_now(world, &n); (at(n), tag) }).collect();
        let shapes = model::model_entities(world).into_iter().map(|(n, _)| { let shape = shape_of(world, &n); (n, shape) }).collect();
        Self { read, bodies, stocks, held, others, all, shapes, tagged, turned, beside }
    }

    /// A tag moves a body too, in a setup that holds the part turned (#8877).
    pub(super) fn moved(&self, world: &World, op: &Operation) -> bool {
        let turned = self.turned || alignment(world, op.setup.as_deref()).is_some();
        let untagged = |n: &String| model::find_by_name(world, n).is_some_and(|e| !model::is_fixture(world, &e));
        self.bodies.iter().chain(&self.others).any(|(name, at)| lies(world, name) != *at || turned && self.tagged.contains(name) != tagged_now(world, name))
            || turned && self.beside.iter().any(untagged)
            || self.others.iter().any(|(name, _)| !self.has_shape_of_copy(world, name))
            || self.brought_in(world, op)
            || self.stock_left_a_fixture(world, op)
    }

    /// Whether the body has the shape now that it had at the copy. The new shape of a body
    /// that the copy could cut has its own note ([`super::shapes`]), so it is not told here.
    fn has_shape_of_copy(&self, world: &World, name: &str) -> bool {
        self.bodies.iter().any(|(n, _)| n == name) || self.shapes.iter().any(|(n, shape)| n == name && *shape == shape_of(world, name))
    }

    /// Whether the copied operation could cut a fixture.
    pub(super) fn had_fixture(&self) -> bool {
        !self.tagged.is_empty()
    }

    /// Whether the stock of the copy stands at another place now, and a fixture is in it
    /// or was: the fixture did not go along. An operation on a DXF profile shows it in
    /// no other way (#9767). A stock of another shape is a question of [`Self::differs`].
    fn stock_left_a_fixture(&self, world: &World, op: &Operation) -> bool {
        let now = Self::of(world, op, self.read);
        let moved = |(name, shape, at): &StockNow| now.stocks.iter().any(|(n, s, to)| n == name && s == shape && !crate::setup_relative::same(Some(*at), Some(*to)));
        self.stocks.iter().any(moved) && self.others.iter().chain(&now.others).any(|(n, _)| tagged_now(world, n))
    }

    /// Whether a body came into the stock of the copy since then (#9754), by a move, by
    /// a tag or by a new version (#9842). A block of the same name or the same shape is
    /// the same one, also in another setup: a setup that holds the part turned has its own
    /// one at another place. It can have a second stock beside the carried one, so one of
    /// them is enough.
    fn brought_in(&self, world: &World, op: &Operation) -> bool {
        let now = Self::of(world, op, self.read);
        let same = now.stocks.iter().map(|s| &s.0).eq(self.stocks.iter().map(|s| &s.0))
            || now.stocks.iter().any(|s| self.stocks.iter().any(|copied| copied.0 == s.0 || copied.1 == s.1));
        let turned = self.turned || now.turned;
        let was_there = |body: &(String, Option<Location>)| self.all.iter().any(|(b, tag)| b == body && (!turned || *tag == tagged_now(world, &b.0)));
        same && now.others.iter().any(|body| !was_there(body) || !self.has_shape_of_copy(world, &body.0))
    }

    /// Whether the operation can cut a different body where it goes, and no
    /// part says how its places get there: the part is known on one side only,
    /// or on none, or it is not in the stock that is there now.
    pub(super) fn differs(&self, world: &World, op: &Operation, copied: &Part, now: &Part) -> bool {
        let there = Self::of(world, op, self.read);
        // An equal block at the same place is the same one, also in another
        // setup. With no body in the old one, nothing says what the new one is.
        let same = there.stocks.iter().map(|s| (&s.1, &s.2)).eq(self.stocks.iter().map(|s| (&s.1, &s.2)));
        let left = !same && !there.stocks.is_empty() && (self.held.is_empty() || self.held.iter().any(|b| !in_stocks(world, b, &there.stocks)));
        match (copied, now) {
            // The places went from the one part to the other.
            (Part::One(a), Part::One(b)) if a != b => false,
            (Part::One(_), Part::One(_)) => left,
            (Part::One(_), Part::Unknown(_)) => true,
            (Part::Unknown(_), _) => left || !self.bodies.iter().all(|(name, _)| there.bodies.iter().any(|(other, _)| name == other))
                // A part in the carried box of the copy that cannot be cut there.
                || self.others.iter().any(|(name, _)| !self.tagged.contains(name) && !there.bodies.iter().chain(&there.others).any(|(other, _)| name == other)),
        }
    }
}

fn in_stocks(world: &World, body: &str, stocks: &[StockNow]) -> bool {
    stocks.iter().any(|(name, ..)| in_stock(world, body, name))
}

/// Whether the stock is made from the body, or the body lies in it.
fn in_stock(world: &World, body: &str, name: &str) -> bool {
    let (Some(e), Some(stock)) = (model::find_by_name(world, body), model::find_by_name(world, name)) else { return false };
    match model::stock_def_of(world, &stock) {
        Some(StockShape::FromModel { source }) => source == body,
        _ => lies_in(world, &e, name, &stock),
    }
}

fn lies(world: &World, name: &str) -> Option<Location> {
    model::find_by_name(world, name).map(|e| model::transform_of(world, &e).unwrap_or_default())
}
