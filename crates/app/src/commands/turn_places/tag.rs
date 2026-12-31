//! #8877: a tag or an untag moves the body in a setup that holds the part
//! turned: an alignment turns a part and no fixture (`setup_align::pose_in`).
//! So the tag commands carry the places of its operations and ask for a check,
//! as a move of the body does.
//! Provenance: our own fixture and setup frame laws.

use std::collections::HashSet;

use flecs_ecs::prelude::{Entity, World};

use super::bodies::{self, Part, Stocks, can_cut, naming_sources, part_in, source_of, stock_at, tagged_now};
use super::castings;
use super::in_block::{self, Moved, is_at_one_of, meets};
use super::{Changes, CommandError, Folders, Frame, Ride, pattern};
use crate::schema::{Location, Operation};
use crate::setup_align::{alignment, compose, inverse};
use crate::stock::StockShape;
use crate::{model, setup};

impl Changes {
    /// What the tag (`tags`) or the untag of `name` does. Nothing, when the
    /// body has that state already.
    pub(in crate::commands) fn tag(world: &World, name: &str, tags: bool) -> Result<Self, CommandError> {
        if !setup_turns(world) || model::find_by_name(world, name).is_none_or(|e| model::is_fixture(world, &e) == tags) {
            return Ok(Self(Vec::new(), Vec::new()));
        }
        // The blocks that name no part, and that the body can be the part of
        // while it has no tag (#8906). A body that loses its tag was cut there
        // or not, and nothing says it: so each block that it has a share of. A tag
        // can take the body into a block that it was away from (#9131).
        let loose = if tags {
            let mut stocks = castings::unnamed_stocks(world, name, Moved::Nothing);
            stocks.extend(blocks(world, |block| has_share_as_fixture(world, name, block)));
            stocks
        } else {
            blocks(world, |block| has_share(world, name, block))
        };
        // How the body moves in the setup of the operation. A tilted plane is a
        // place of the document, where the body stands still.
        let step = |op: &Operation| -> Option<Location> {
            let a = alignment(world, op.setup.as_deref()).filter(|_| Frame::of(world, op) != Frame::Document)?;
            can_be_cut(world, op, name, &loose).then(|| if tags { inverse(a) } else { a })
        };
        let folders = folders(world, |op| step(op).is_some());
        // The stock stands still, and picks on several bodies have no one move:
        // their places stay, and the user is asked.
        let change = |op: &Operation| Ok(step(op).filter(|_| Frame::of(world, op) == Frame::Setup && source_of(world, op, op.setup.as_deref()).as_deref() == Some(name)));
        Self::collect(world, folders, change, |op| step(op).is_some(), false)
    }

    pub(in crate::commands) fn is_empty(&self) -> bool {
        self.0.is_empty() && self.1.is_empty()
    }
}

fn setup_turns(world: &World) -> bool {
    crate::setup_align::any_aligned(world)
}

/// The folders of the turned setups with a member that the tag moves. Not each
/// folder, as for a turn of the body: a clamp gets its tag in most documents,
/// and it is no part there.
fn folders(world: &World, moved: impl Fn(&Operation) -> bool) -> Folders {
    let ops = setup::operation_order(world).into_iter();
    let names: HashSet<String> = ops.filter(|(_, e)| model::operation_of(world, e).is_some_and(|op| moved(&op))).map(|(name, _)| name).collect();
    let turned = setup::names(world).into_iter().filter_map(|s| alignment(world, Some(&s)).map(|a| (s, a)));
    turned.flat_map(|(s, a)| pattern::folders(world, Some(&s), a)).filter(|(_, def, _)| def.members.iter().any(|m| names.contains(m))).collect()
}

/// The alignment that turns the part of an operation: none for a fixture
/// (`setup_align::pose_in`). Where nothing shows the part, each body that the
/// operation can cut is read, as for a turn of its setup.
pub(super) fn turn_of(world: &World, op: &Operation, part: &Part) -> Location {
    let turns = match part {
        Part::One(name) => !tagged_now(world, name),
        Part::Unknown(_) => turn_with_setup(world, op).0,
    };
    alignment(world, op.setup.as_deref()).filter(|_| turns).unwrap_or_default()
}

/// Whether the places went along with a turn that a fixture under the operation
/// does not make: nothing shows the part, and only some of the bodies turn.
pub(super) fn some_stay(world: &World, op: &Operation, part: &Part) -> bool {
    let unnamed = || matches!(part, Part::Unknown(_)) || !castings::in_castings(world, op, Stocks::All, |_| Moved::Nothing).is_empty();
    unnamed() && Frame::of(world, op) == Frame::Setup && turn_with_setup(world, op) == (true, true)
}

/// Whether a turn of its setup moves a body that the operation can cut, and
/// whether one stays: a fixture. With both, the places go along and ask. The block
/// of the setup can name a fixture while the part is in the carried box, so the
/// bodies in that box are read too, and so are those in a casting (#9722).
pub(super) fn turn_with_setup(world: &World, op: &Operation) -> (bool, bool) {
    let mut names = can_cut(world, op, Stocks::All);
    names.extend(bodies::in_carried_box(world, op));
    names.extend(castings::in_castings(world, op, Stocks::All, |_| Moved::Nothing));
    let fixtures = names.iter().filter(|n| tagged_now(world, n)).count();
    (fixtures == 0 || fixtures < names.len(), fixtures > 0)
}

/// Whether a turn that holds the part by `turn` in the setup of the operation moves what
/// the operation cuts against a fixture, which stands still. A DXF profile does not turn
/// with the part: it goes where its stock goes. A casting turns with its setup, also
/// where the XY of the profile stays (#9767).
pub(super) fn leaves_a_fixture(world: &World, op: &Operation, turn: Location, profile: Option<Ride>) -> bool {
    let both = || turn_with_setup(world, op) == (true, true);
    match Frame::of(world, op) {
        Frame::Document => false,
        Frame::Setup => both() || castings::turns_onto(world, op, turn),
        Frame::Stock => {
            let rides = matches!(profile, Some(Ok(delta)) if !crate::setup_relative::same(Some(delta), None));
            let now = alignment(world, op.setup.as_deref()).unwrap_or_default();
            rides && both() || castings::turns_onto(world, op, now) || castings::turns_onto(world, op, turn)
        }
    }
}

fn blocks(world: &World, with: impl Fn(&str) -> bool) -> Vec<String> {
    model::named_entities(world).into_iter().map(|(name, _)| name).filter(|name| with(name)).collect()
}

/// A body and a block. A block that is made from the body itself names it, so it is
/// not one here. One that is made from another model is a casting, and the body can
/// be the part in it (#9722).
fn body_and_block(world: &World, body: &str, block: &str) -> Option<(Entity, Entity)> {
    let (e, stock) = model::find_by_name(world, body).zip(model::find_by_name(world, block))?;
    model::stock_def_of(world, &stock).is_some_and(|s| !matches!(s, StockShape::FromModel { source } if source == body)).then_some((e, stock))
}

/// Whether the fixture `body` has a share of the block, in the setup of the
/// block or in one that takes it from there.
pub(super) fn has_share(world: &World, body: &str, block: &str) -> bool {
    body_and_block(world, body, block).is_some_and(|(e, stock)| in_block::has_share(world, &e, block, &stock, Moved::Nothing)) || has_share_as_fixture(world, body, block)
}

/// Whether `body` has a share of the block where a tag puts it: no setup turns a
/// fixture, so it stands at its place in the document. It is read before the tag.
fn has_share_as_fixture(world: &World, body: &str, block: &str) -> bool {
    let turns = || std::iter::once(Location::default()).chain(carried_turns(world, block)).collect();
    body_and_block(world, body, block).is_some_and(|(e, stock)| is_at_one_of(world, &e, turns(), &stock, meets))
}

/// How a body that stands still in a setup with the carried block lies to that
/// block as its own setup holds it. The block turns from the one setup to the
/// other (`setup_relative::transform_between`), and a fixture does not.
fn carried_turns(world: &World, block: &str) -> Vec<Location> {
    setup::names(world).into_iter().filter_map(|s| carried_turn(world, Some(&s), block)).collect()
}

/// The same for the one `setup`. `None` when it does not take the block from another one.
pub(super) fn carried_turn(world: &World, setup: Option<&str>, block: &str) -> Option<Location> {
    let turn = |setup: Option<&str>| alignment(world, setup).unwrap_or_default();
    let (origin, _) = crate::setup_stock::walk_carried_origin(world, setup, false)?;
    (setup::stock_entity_name(world, Some(&origin)) == block).then(|| compose(turn(Some(&origin)), inverse(turn(setup))))
}

/// Whether the operation can cut `body`, for a tag or an untag of it. A clamp
/// beside a stock that holds a part is not in `loose`, so it asks nothing. A block
/// of the setup can name the wrong one of the bodies in the carried box (#8952), so
/// each of them asks, as at its move.
fn can_be_cut(world: &World, op: &Operation, body: &str, loose: &[String]) -> bool {
    bodies::cuts_unnamed(world, op, loose, false) || naming_sources(world, op, Stocks::All).iter().any(|source| {
        source == body || stock_at(world, source).is_some() && match part_in(world, source) {
            Part::One(name) => name == body,
            Part::Unknown(list) => list.iter().any(|n| n == body),
        }
    })
}
