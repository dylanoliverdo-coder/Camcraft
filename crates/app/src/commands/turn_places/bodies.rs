//! #8605: a part that is tagged as a fixture moves with the fixture commands
//! (a move, a turn, a place on a plate, an edit of what it stands on). An
//! operation can still cut it: a soft jaw is cut in one setup and holds the
//! part in the next. So these moves carry the places of its operations too.
//!
//! An operation on the stock cuts the body too: its places belong to the part
//! in the stock ([`part_in`]).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::castings::{made_from, shares, shares_in_one};
use super::in_block::{Moved, lies_in, share_in_each};
use super::source_profiles;
use crate::model;
use crate::operation::SrcRef;
use crate::schema::{Location, Operation};
use crate::stock::StockShape;

/// A vise or a plate that CamCraft made. An imported vise can be a part too:
/// nothing in the document says which one it is. A soft jaw or a block (an
/// accessory), a mod-vise jaw and an extruded profile are cut to fit a part, so
/// they can be the part too: they are not read here, and their move asks
/// ([`part_in`]).
///
/// The sizes of a vise can stay on a body that an import gave another shape
/// (`UpdateModel`, a saved project). That shape is steel of the user, so the sizes count
/// only while the mesh is the one that they make (`vise_print::built_in`, #9881).
pub(super) fn is_workholding(world: &World, body: &str) -> bool {
    let Some(e) = model::find_by_name(world, body) else { return false };
    crate::fixture::def_of(world, &e).is_some_and(|d| d.plate.plate.is_some() || (d.vise.is_some() && crate::vise_print::built_in(world, &e)))
}

/// The part that the places of an operation belong to. The move of a body,
/// the paste and the load all ask here, so a tag hides the part from none.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Part {
    One(String),
    /// Nothing shows which body it is: each tagged body that can be it.
    Unknown(Vec<String>),
}

/// The operation cuts a tagged body, or not: only the user can say it.
pub const LOOSE: &str = "the part of this operation was moved, or it is a different one now: check the places, then confirm the review";

/// It stands beside `REPICK`: a new list of holes answers that note, and says
/// nothing of the other places.
pub(super) fn ask(notes: &mut Vec<String>) {
    if !notes.iter().any(|n| n == LOOSE) {
        notes.insert(0, LOOSE.to_owned());
    }
}

/// The part in a stock: the model it is made from, else the only part of the
/// document (as `MoveModel` reads it).
///
/// A tagged body is a fixture by the word of the user. It is never read as the
/// part from where it stands: a clamp can lie in the block, sink into it or
/// touch it, as a part can. So where no body without a tag lies in the stock
/// and a tagged one is there, the part is unknown: its move carries nothing,
/// and the operations on the stock ask for a check. The same holds for the body
/// that a stock was made from: a fixture command moves no stock.
pub(super) fn part_in(world: &World, name: &str) -> Part {
    let Some(stock) = model::find_by_name(world, name) else { return Part::Unknown(Vec::new()) };
    if let Some(StockShape::FromModel { source }) = model::stock_def_of(world, &stock) {
        return if tagged_now(world, &source) { Part::Unknown(vec![source]) } else { Part::One(source) };
    }
    let (tagged, parts): (Vec<_>, Vec<_>) = model::model_entities(world).into_iter().partition(|(_, e)| model::is_fixture(world, e));
    let fixtures: Vec<_> = tagged.into_iter().filter(|(n, _)| !is_workholding(world, n)).collect();
    if fixtures.is_empty() || parts.iter().any(|(_, e)| lies_in(world, e, name, &stock)) {
        return match parts.as_slice() {
            [(only, _)] => Part::One(only.clone()),
            _ => Part::Unknown(Vec::new()),
        };
    }
    Part::Unknown(fixtures.into_iter().chain(parts).map(|(n, _)| n).collect())
}

/// The stocks that say which part an operation on `SrcRef::Stock` cuts: the one
/// that names it, and a second one that can disagree.
///
/// A setup that takes what the setup before it leaves cuts the carried stock,
/// and can have no stock entity of its own (#8878). A carry that the simulation
/// refuses still names its stock here, because the places of the operation belong
/// to its part. A carried box can name no part, or the wrong one. The block of the
/// setup itself still can, so it is read too: a move that only the second stock
/// goes with is a question. A block left over from a body that has no share of the
/// carried box says nothing of what is cut (#8952). A DXF profile is different: it
/// lies on the stock of its own setup (`sketch::stock_face`).
pub(super) fn standing_stocks(world: &World, setup: Option<&str>) -> (String, Option<String>) {
    let own = crate::setup::stock_entity_name(world, setup);
    let Some(carried) = carried_stock(world, setup).filter(|c| *c != own) else { return (own, None) };
    if crate::setup::stock_entity(world, setup).is_none() {
        return (carried, None);
    }
    let left_over = made_from(world, &own).is_some_and(|body| !tagged_now(world, &body) && !share_in_each(world, &body, &carried));
    if left_over || made_from(world, &carried).is_some() || names_none(world, &own) { (carried, Some(own)) } else { (own, Some(carried)) }
}

/// The stock where the carry into the setup starts.
pub(super) fn carried_stock(world: &World, setup: Option<&str>) -> Option<String> {
    let (origin, _) = crate::setup_stock::walk_carried_origin(world, setup, false)?;
    crate::setup::stock_entity(world, Some(&origin)).map(|_| crate::setup::stock_entity_name(world, Some(&origin)))
}

/// The bodies without a tag that have a share of the stock.
pub(super) fn parts_with_share(world: &World, stock: &str) -> Vec<String> {
    let parts = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e));
    parts.map(|(n, _)| n).filter(|n| shares(world, n, stock, Moved::Nothing)).collect()
}

/// The bodies without a tag in the carried box of an operation on the stock, where
/// the box names no part. The block of its setup can name a different body, so
/// [`can_cut`] can be without them (#8952).
pub(super) fn in_carried_box(world: &World, op: &Operation) -> Vec<String> {
    let carried = carried_stock(world, op.setup.as_deref()).filter(|n| op.src == SrcRef::Stock && names_none(world, n));
    carried.map_or_else(Vec::new, |n| parts_with_share(world, &n))
}

/// Whether nothing says which part is in the stock.
fn names_none(world: &World, stock: &str) -> bool {
    matches!(part_in(world, stock), Part::Unknown(list) if list.is_empty())
}

/// The one entity that the operation has as its source: the stock, or the
/// body or the stock that its picks are on. `None` for picks on several.
pub(super) fn source_of(world: &World, op: &Operation, setup: Option<&str>) -> Option<String> {
    match &op.src {
        SrcRef::Entity(n) => Some(n.clone()),
        SrcRef::Selection(items) => {
            let first = items.first()?;
            items.iter().all(|i| i.entity == first.entity).then(|| first.entity.clone())
        }
        SrcRef::Stock => Some(standing_stocks(world, setup).0),
    }
}

/// The stock that is the source of the operation, by itself or by a face.
fn stock_of(world: &World, op: &Operation, setup: Option<&str>) -> Option<String> {
    let name = source_of(world, op, setup)?;
    let is_stock = || model::find_by_name(world, &name).is_some_and(|e| model::stock_def_of(world, &e).is_some());
    (op.src == SrcRef::Stock || is_stock()).then_some(name)
}

/// The body that the places of the operation belong to: its one source, or
/// the part in its stock.
pub(super) fn part_of(world: &World, op: &Operation, setup: Option<&str>) -> Part {
    match stock_of(world, op, setup) {
        Some(stock) => part_in(world, &stock),
        None => source_of(world, op, setup).map_or(Part::Unknown(Vec::new()), Part::One),
    }
}

/// The part of a copy at its paste. It is the part of the copy, also when it
/// has a tag now or has left its stock. A stock made from another model names
/// its own.
pub(super) fn part_now(world: &World, op: &Operation, copied: &Part) -> Part {
    let Part::One(name) = copied else { return copied.clone() };
    let setup = op.setup.as_deref();
    let stock = stock_of(world, op, setup);
    let source = stock.as_ref().and_then(|n| made_from(world, n));
    if stock.is_none() || source.is_some_and(|source| &source != name) || model::find_by_name(world, name).is_none() {
        return part_of(world, op, setup);
    }
    copied.clone()
}

/// Which stocks of an operation on a DXF profile are read: the one of its setup, or also
/// the one that its setup takes from the setup before it. Else the two are the same.
#[derive(Clone, Copy)]
pub(super) enum Stocks { Own, All }

pub(super) fn stock_at(world: &World, name: &str) -> Option<(StockShape, Location)> {
    let e = model::find_by_name(world, name)?;
    Some((model::stock_def_of(world, &e)?, model::transform_of(world, &e).unwrap_or_default()))
}

/// The bodies that an operation can cut: its sources, and for a stock the part
/// in it. With several parts nothing shows which one, so each of them counts.
pub(super) fn can_cut(world: &World, op: &Operation, read: Stocks) -> Vec<String> {
    let mut names = Vec::new();
    for source in naming_sources(world, op, read) {
        if stock_at(world, &source).is_none() {
            names.push(source);
            continue;
        }
        match part_in(world, &source) {
            Part::One(name) => names.push(name),
            Part::Unknown(list) if list.is_empty() => {
                let parts = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e));
                names.extend(parts.map(|(name, _)| name));
            }
            Part::Unknown(list) => names.extend(list),
        }
    }
    names
}

/// The [`sources`]. Of two stocks under one operation, the one that names a part
/// says it. A block left over from another body does not ([`standing_stocks`]).
pub(super) fn naming_sources(world: &World, op: &Operation, read: Stocks) -> Vec<String> {
    let mut from = sources(world, op, read);
    if op.src == SrcRef::Stock {
        let none = names_none(world, &standing_stocks(world, op.setup.as_deref()).0);
        from.retain(|s| names_none(world, s) == none);
    }
    from
}

/// The entities that the source of an operation names itself.
pub(super) fn picked(op: &Operation) -> Vec<String> {
    match &op.src {
        SrcRef::Stock => Vec::new(),
        SrcRef::Entity(n) => vec![n.clone()],
        SrcRef::Selection(items) => items.iter().map(|i| i.entity.clone()).collect(),
    }
}

/// Each entity that the operation cuts by its source. A DXF profile lies on
/// the stock of the setup, so its stock is one too. The setup can cut what the setup
/// before it leaves: then that stock is cut below the profile (#9767).
pub(super) fn sources(world: &World, op: &Operation, read: Stocks) -> Vec<String> {
    let mut names = picked(op);
    if op.src == SrcRef::Stock {
        let (named, second) = standing_stocks(world, op.setup.as_deref());
        names.extend(std::iter::once(named).chain(second));
    }
    if !source_profiles(world, &op.src).is_empty() {
        names.push(crate::setup::stock_entity_name(world, op.setup.as_deref()));
        names.extend(carried_stock(world, op.setup.as_deref()).filter(|_| matches!(read, Stocks::All)));
    }
    names.sort_unstable();
    names.dedup();
    names
}

/// Whether the operation cuts the fixture `body`, or one of the stocks that it
/// can be the part of. Its move asks for a check of each such operation, with a
/// stored place or not: the stock, a typed height and the work offset stay.
pub(super) fn cuts(world: &World, op: &Operation, body: &str, stocks: &[String]) -> bool {
    sources(world, op, Stocks::All).iter().any(|n| n == body || stocks.contains(n))
}

/// Whether the places of the operation can come from the part `body` (#8811): it
/// cuts the body, or a stock that is made from it or from no model. A stock that is
/// made from another model (a casting) counts when the body has a share of it, as it is
/// now or after the change `to` (#9842).
pub(super) fn places_from(world: &World, op: &Operation, body: &str, to: Moved) -> bool {
    let holds = |stock: &str| made_from(world, stock).is_none_or(|source| source == body || shares_in_one(world, body, stock, to));
    sources(world, op, Stocks::All).iter().any(|n| n == body || (stock_at(world, n).is_some() && holds(n)))
}

/// Whether the operation cuts one of `stocks` ([`super::castings::unnamed_stocks`]), and no other
/// stock under it names its part. A block of the setup can name the wrong one of
/// the bodies in the carried box (#8952). So the move of each of them asks, also
/// when the places go along with it.
pub(super) fn cuts_unnamed(world: &World, op: &Operation, stocks: &[String], goes_along: bool) -> bool {
    let carried = || carried_stock(world, op.setup.as_deref()).filter(|n| op.src == SrcRef::Stock && stocks.contains(n));
    naming_sources(world, op, Stocks::All).iter().any(|n| stocks.contains(n))
        || carried().is_some_and(|n| !goes_along || parts_with_share(world, &n).len() > 1)
}

pub(super) fn tagged_now(world: &World, body: &str) -> bool {
    model::find_by_name(world, body).is_some_and(|e| model::is_fixture(world, &e))
}

/// Whether the operation is on a stock and its part is a fixture now: a move of
/// it since the copy carries no place.
pub(super) fn on_stock_of_fixture(world: &World, op: &Operation, part: &Part) -> bool {
    matches!(part, Part::One(name) if tagged_now(world, name)) && stock_of(world, op, op.setup.as_deref()).is_some()
}
