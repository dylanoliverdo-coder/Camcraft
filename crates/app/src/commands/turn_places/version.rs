//! #8811: an operation keeps the places that it stores (a hole list, a slot,
//! a tab) when a new version of its part comes in. A new mesh has no pose, so
//! nothing can say if the shape in it is turned, mirrored or moved, and a
//! hole of the same size can stand at the old place. So each new shape asks
//! for a review of the places, and the post waits. The pattern folders have
//! their own note for the direction of the copies (`pattern`, #8636).
//! Provenance: our own review note law (#8412).

use flecs_ecs::prelude::{Entity, World};

use super::in_block::Moved;
use super::{LOOSE, bodies, castings, finds_its_target, holds_place, round};
use crate::fixture_clash::place;
use crate::geometry::{Triangle, revision};
use crate::schema::{Location, Operation};
use crate::{model, setup};

/// The review note of the operation. Only the user can clear it
/// (`MarkOperationReviewed`): an edit of the list can keep the old place.
pub const VERSION: &str = "a new version of the part came after the places were given: check the places, and pick them again if they are wrong";

/// Operations that get the note: key, and the notes before.
pub(crate) type Placed = Vec<(String, Vec<String>)>;

/// The operations that store a place which can come from the body `e`, named
/// `name`. A fixture can be the part too (a soft jaw), so its new version asks
/// where its turn asks (`Changes::model`), also in a stock that the setup of the
/// operation takes from another setup (#9827). The world has the old shape still, so the
/// `new` one is read too: a shape that comes into a casting asks as one that is in it (#9842).
/// A vise or a plate is read as one that CamCraft edits: it stays no part ([`replaced_on`]).
pub(crate) fn placed_on(world: &World, name: &str, e: &Entity, new: &[Triangle]) -> Placed {
    asked_by(world, name, e, if bodies::is_workholding(world, name) { Moved::Nothing } else { Moved::Shape(new, None) })
}

/// The operations that ask because an import makes the vise or the plate `e` steel of the
/// user: from then on it can be the part, so its `new` shape in a stock asks as that of
/// each other fixture (#9842). Nothing for a body that is no vise and no plate.
pub(crate) fn replaced_on(world: &World, name: &str, e: &Entity, new: &[Triangle]) -> Placed {
    if bodies::is_workholding(world, name) { asked_by(world, name, e, Moved::Shape(new, None)) } else { Placed::new() }
}

/// The operations that ask because one command gives the fixture `name` the `new` shape
/// and moves it `to` another place: neither the update nor the move reads that shape at
/// that place (#9842). The same shape is read by the move.
pub(crate) fn placed_at(world: &World, name: &str, new: &[Triangle], to: Location) -> Placed {
    let Some(e) = model::find_by_name(world, name) else { return Placed::new() };
    if model::geometry_signature(world, &e) == Some(revision::signature(&model::features_of_local(new))) {
        return Placed::new();
    }
    asked_by(world, name, &e, Moved::Shape(new, Some(to)))
}

/// The operations that ask because an import gives the body `name` the `new` shape and a
/// fixture tag of `setup` in one step, with the note of the step. The body has no tag before
/// (#10015), or it is not in the document (#10018). A setup that holds the part turned turns
/// a body with no tag and no fixture, so the update reads the new shape where the fixture
/// never stands. The same shape again is a tag only ([`tagged_in`]), and it makes a vise or a
/// plate steel of the user, so that one is read as each other fixture (#10060). Another shape
/// of a fixture is read by the update, with the tag that it has before: so the import asks with
/// the new one, and only for the solid that comes in (#10111).
pub(crate) fn tagged_on(world: &World, name: &str, new: &[Triangle], setup: Option<&str>) -> (Placed, &'static str) {
    let Some(e) = model::find_by_name(world, name) else {
        return (rows(world, |op| meets(world, op, name, &[new.to_vec()], setup)), LOOSE);
    };
    if model::geometry_signature(world, &e) == Some(revision::signature(&model::features_of_local(new))) {
        return (tagged_as(world, name, setup, Moved::Shape(new, None)), LOOSE);
    }
    let to = Moved::Shape(new, None);
    if model::is_fixture(world, &e) {
        let comes = comes_to(world, name, &e, to);
        return (rows(world, |op| castings::cuts_unread(world, op, name, setup, &comes)), VERSION);
    }
    let solids = solids_of(world, name, &e, to);
    (rows(world, |op| meets(world, op, name, &solids, setup)), VERSION)
}

/// Whether the operation cuts a stock with one of the `solids` of the fixture `name` of `setup`
/// in it. An operation with its places on the part cuts the stock too (#10060): it counts when
/// the fixture is of another setup ([`castings::cuts_unread`]).
fn meets(world: &World, op: &Operation, name: &str, solids: &[Vec<Triangle>], setup: Option<&str>) -> bool {
    castings::cuts_solid(world, op, name, solids) || castings::cuts_unread(world, op, name, setup, solids)
}

/// The operations that ask because the body `name` gets the fixture tag of `setup` where it
/// stands (#10060). The gouge check reads a body with no tag, and the strike check of a setup
/// reads the fixtures of that setup only. So the tag, or a tag of another setup, can take the
/// body away from the check that held the post. It asks each operation that cuts a stock with
/// the solid in it ([`meets`]), as a move of the fixture to that place does. An operation of
/// `setup` that has only this body in its stock cuts the body itself, and the strike check reads
/// it from now on: it asks nothing. The tag that the body has already changes nothing.
pub(crate) fn tagged_in(world: &World, name: &str, setup: Option<&str>) -> Placed {
    tagged_as(world, name, setup, Moved::Nothing)
}

/// [`tagged_in`], for the solid of the body as it is after the `step`.
fn tagged_as(world: &World, name: &str, setup: Option<&str>, step: Moved) -> Placed {
    let Some(e) = model::find_by_name(world, name) else { return Placed::new() };
    let to = setup::effective(world, setup);
    let is_to = |declared: Option<&str>| setup::effective(world, declared) == to;
    if crate::fixture::def_of(world, &e).is_some_and(|def| is_to(def.setup.as_deref())) {
        return Placed::new();
    }
    let solids = solids_of(world, name, &e, step);
    let cuts_it = |op: &Operation| {
        let from = bodies::sources(world, op, bodies::Stocks::All);
        from.iter().filter(|n| bodies::stock_at(world, n).is_some()).all(|n| bodies::part_in(world, n) == bodies::Part::One(name.to_owned()))
    };
    rows(world, |op| !(is_to(op.setup.as_deref()) && cuts_it(op)) && meets(world, op, name, &solids, setup))
}

/// A part with no tag asks each operation that stores a place: the others read the new
/// shape at their next generation. A fixture has no such reader in the setup that cuts it, and
/// a typed height stays. So it asks each operation that cuts a stock with its solid in it,
/// as its move does (#10018). An operation on the fixture itself reads its new shape. One with
/// its places on the part cuts the stock too, and no check of another setup reads the fixture:
/// it asks when the new solid is in the stock ([`castings::cuts_unread`], #10111). A stock that
/// is made from the body gets the shape too, and can come round a fixture ([`round`], #10144).
fn asked_by(world: &World, name: &str, e: &Entity, new: Moved) -> Placed {
    let left = round::reshaped(world, name, new);
    if !model::is_fixture(world, e) {
        return rows(world, |op| (holds_place(&op.params) && bodies::places_from(world, op, name, new)) || round::comes_round(world, op, &left));
    }
    let (stocks, solids) = (castings::stocks_of(world, name, new), solids_of(world, name, e, new));
    let places = |op: &Operation| bodies::cuts(world, op, name, &stocks) || castings::in_carried_stock(world, op, name, new);
    let (tag, comes) = (tag_of(world, e), comes_to(world, name, e, new));
    rows(world, |op| (holds_place(&op.params) && places(op)) || castings::cuts_solid(world, op, name, &solids) || castings::cuts_unread(world, op, name, tag.as_deref(), &comes) || round::comes_round(world, op, &left))
}

/// The setup that the fixture is tagged for, as it is declared.
pub(super) fn tag_of(world: &World, e: &Entity) -> Option<String> {
    crate::fixture::def_of(world, e).and_then(|def| def.setup)
}

/// Whether the move of the fixture `name` to `to` brings it into the stock round the part of an
/// operation that no check holds ([`castings::cuts_unread`]). Only the new place is read: a
/// fixture that goes out of the stock is not in the way of a tool on the part any more.
pub(super) fn moves_in<'a>(world: &'a World, name: &'a str, to: Location) -> impl Fn(&Operation) -> bool + 'a {
    let found = std::cell::LazyCell::new(move || model::find_by_name(world, name).map(|e| (tag_of(world, &e), comes_to(world, name, &e, Moved::Body(to)))));
    move |op| found.as_ref().is_some_and(|(tag, comes)| castings::cuts_unread(world, op, name, tag.as_deref(), comes))
}

/// The solid of the fixture as it stands, and as it stands after the change `to`. A vise or a
/// plate of CamCraft is no part before the change ([`bodies::is_workholding`]).
fn solids_of(world: &World, name: &str, e: &Entity, to: Moved) -> Vec<Vec<Triangle>> {
    let stands = comes_to(world, name, e, Moved::Body(model::transform_of(world, e).unwrap_or_default()));
    stands.into_iter().chain(comes_to(world, name, e, to)).collect()
}

/// The solid of the fixture where the change `to` puts it, or none. A vise or a plate of
/// CamCraft is no part until an import gives it another shape.
fn comes_to(world: &World, name: &str, e: &Entity, to: Moved) -> Vec<Vec<Triangle>> {
    let at = |tris: &[Triangle], at: Location| tris.iter().map(|t| place(*t, at)).collect();
    match to {
        Moved::Shape(new, to) => vec![at(new, to.unwrap_or_else(|| model::transform_of(world, e).unwrap_or_default()))],
        Moved::Body(to) => model::facets_of(world, e).filter(|_| !bodies::is_workholding(world, name)).map(|tris| at(&tris, to)).into_iter().collect(),
        Moved::Nothing | Moved::Block(_) => Vec::new(),
    }
}

/// Each operation that `asks`, with its notes. The probe of the work offset finds its
/// target again at each generation, so it asks nothing.
fn rows(world: &World, asks: impl Fn(&Operation) -> bool) -> Placed {
    let all = setup::operation_order(world).into_iter();
    all.filter_map(|(key, e)| {
        let op = model::operation_of(world, &e)?;
        let meta = model::operation_meta_of(world, &e);
        let probe = meta.setup_work_offset_probe && finds_its_target(&op.params);
        (!probe && asks(&op)).then_some((key, meta.needs_review))
    })
    .collect()
}

/// Forward adds the note to the notes that stand then: the same update can
/// write a followed pick (#3915) before.
pub(crate) fn write_placed(world: &World, rows: &Placed, forward: bool) {
    write_note(world, rows, VERSION, forward);
}

/// [`write_placed`], with the note of the step.
pub(crate) fn write_note(world: &World, rows: &Placed, note: &str, forward: bool) {
    for (key, before) in rows {
        let Some(e) = model::find_by_name(world, key) else { continue };
        let mut meta = model::operation_meta_of(world, &e);
        if !forward {
            meta.needs_review.clone_from(before);
        } else if !meta.needs_review.iter().any(|n| n == note) {
            meta.needs_review.push(note.to_owned());
        }
        e.entity_view(world).set(meta);
    }
}
