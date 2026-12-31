//! Where a body lies against a stock: in it, with a share of it, or away from
//! it (#8605, #8906, #8952). Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::{Entity, World};

use super::bodies::carried_stock;
use super::tag::carried_turn;
use crate::commands::move_model::aligned_owner;
use crate::fixture_clash::{PENETRATION_MM, clash, place};
use crate::geometry::Triangle;
use crate::operation::SrcRef;
use crate::schema::{Location, Operation};
use crate::setup_align::{self, compose, inverse};
use crate::{model, setup};

/// What a command moves. It is not in the world yet.
#[derive(Clone, Copy)]
pub(super) enum Moved<'a> {
    Nothing,
    /// The body, to this place in the document.
    Body(Location),
    /// The block, by this step in the document. A setup that holds the part turned
    /// sees the step turned too (`MoveModel`, #326).
    Block(Location),
    /// The body gets this shape, in its own frame (#9842). It stands at this place then,
    /// or where it is now.
    Shape(&'a [Triangle], Option<Location>),
}

/// Whether the body lies in the block, where a setup of the block holds it.
pub(super) fn lies_in(world: &World, body: &Entity, name: &str, stock: &Entity) -> bool {
    is_at(world, body, name, stock, Moved::Nothing, within)
}

/// Whether the body has a share of the block ([`meets`]).
pub(super) fn has_share(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved) -> bool {
    is_at(world, body, name, stock, moved, meets)
}

/// Whether the solid of the body is in the block. The jaws of a vise stand round
/// the block and touch it: their boxes meet, and their solids do not.
pub(super) fn sinks_in(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved) -> bool {
    is_at(world, body, name, stock, moved, sinks)
}

/// The test of [`sinks_in`].
pub(super) fn sinks(body: &[Triangle], block: &[Triangle]) -> bool {
    within(body, block) || (meets(body, block) && clash(body, block).is_some())
}

/// Whether the move of `body` to `to` takes it out of the carried box that the
/// operation cuts. The box stays where it is, so the places that go along with
/// the body are not in it any more, and from then on the block of the setup says
/// nothing of what is cut: a later move does not bring them back.
pub(super) fn leaves(world: &World, op: &Operation, body: &str, to: Location, stock_moves: impl Fn(&str) -> bool) -> bool {
    let carried = || carried_stock(world, op.setup.as_deref()).filter(|n| op.src == SrcRef::Stock && !stock_moves(n));
    let Some((name, body)) = carried().zip(model::find_by_name(world, body)) else { return false };
    let Some(stock) = model::find_by_name(world, &name) else { return false };
    // One setup that still has the body in the block does not answer for another.
    let (was, is) = (is_placed(world, &body, &name, &stock, Moved::Nothing, meets), is_placed(world, &body, &name, &stock, Moved::Body(to), meets));
    was.into_iter().zip(is).any(|(was, is)| was && !is)
}

/// Whether the body has a share of the block in each setup that names the block.
pub(super) fn share_in_each(world: &World, body: &str, name: &str) -> bool {
    let Some((body, stock)) = model::find_by_name(world, body).zip(model::find_by_name(world, name)) else { return false };
    let held = is_placed(world, &body, name, &stock, Moved::Nothing, meets);
    !held.is_empty() && !held.contains(&false)
}

fn now(world: &World, body: &Entity) -> Location {
    model::transform_of(world, body).unwrap_or_default()
}

fn is_at(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved, test: fn(&[Triangle], &[Triangle]) -> bool) -> bool {
    is_placed(world, body, name, stock, moved, test).contains(&true)
}

/// The test for the body after the move, as each setup that names the block holds
/// it: a file can give one block to several setups. A turned setup turns each body
/// without a tag (`setup_align::pose_in`), so its place in the document says nothing
/// of the block there. A tagged body can be the part too, so it has that place also.
fn is_placed(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved, test: fn(&[Triangle], &[Triangle]) -> bool) -> Vec<bool> {
    let holds = setup::names(world).into_iter().filter(|s| setup::stock_entity_name(world, Some(s)) == name);
    let mut turns: Vec<_> = holds.map(|s| setup_align::stored(world, &s)).collect();
    if turns.is_empty() || (model::is_fixture(world, body) && !turns.contains(&None)) {
        turns.push(None);
    }
    let (at, back) = after(world, body, name, moved);
    posed(world, body, moved, turns.into_iter().map(|turn| compose(back, turn.map_or(at, |a| compose(a, at)))), stock, test)
}

/// Where the body is after the move. The block stays in the test: a step back of the
/// body gives the same result as the step of the block.
fn after(world: &World, body: &Entity, name: &str, moved: Moved) -> (Location, Location) {
    let at = if let Moved::Body(to) | Moved::Shape(_, Some(to)) = moved { to } else { now(world, body) };
    let back = if let Moved::Block(step) = moved {
        let a = aligned_owner(world, name).unwrap_or_default();
        compose(a, compose(inverse(step), inverse(a)))
    } else {
        Location::default()
    };
    (at, back)
}

/// Whether the solid of a fixture is in the block that `setup` takes from another one.
/// That setup can hold the block turned, and the fixture stands still. It says nothing
/// of an operation in another setup: there the block stands in another way.
pub(super) fn sinks_as_carried(world: &World, setup: Option<&str>, body: &Entity, name: &str, stock: &Entity, moved: Moved) -> bool {
    carried_turn(world, setup, name).is_some_and(|turn| {
        let (at, back) = after(world, body, name, moved);
        posed(world, body, moved, std::iter::once(compose(back, compose(turn, at))), stock, sinks).contains(&true)
    })
}

/// Whether the body passes the test against the block after one of `turns`.
pub(super) fn is_at_one_of(world: &World, body: &Entity, turns: Vec<Location>, stock: &Entity, test: fn(&[Triangle], &[Triangle]) -> bool) -> bool {
    let at = now(world, body);
    posed(world, body, Moved::Nothing, turns.into_iter().map(|turn| compose(turn, at)), stock, test).contains(&true)
}

/// The test for the body at each of `poses`, with the shape that it has after the change.
fn posed(world: &World, body: &Entity, moved: Moved, poses: impl Iterator<Item = Location>, stock: &Entity, test: fn(&[Triangle], &[Triangle]) -> bool) -> Vec<bool> {
    let stands = model::facets_of(world, body);
    let shape = if let Moved::Shape(new, _) = moved { Some(new) } else { stands.as_deref() };
    let (Some(raw), Some(block)) = (shape, model::world_facets(world, stock)) else { return Vec::new() };
    poses.map(|pose| test(&raw.iter().map(|t| place(*t, pose)).collect::<Vec<_>>(), &block)).collect()
}

/// The range of the facets along each axis.
fn spans(tris: &[Triangle]) -> [(f64, f64); 3] {
    let axes: [fn(&crate::geometry::Point3) -> f64; 3] = [|p| p.x, |p| p.y, |p| p.z];
    axes.map(|axis| {
        tris.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| axis(&p)).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
    })
}

/// Whether the box of `inner` lies in the box of `outer`: a part as large as
/// its stock touches it on each side and sinks nowhere.
fn within(inner: &[Triangle], outer: &[Triangle]) -> bool {
    !inner.is_empty() && spans(inner).into_iter().zip(spans(outer)).all(|(a, b)| a.0 >= b.0 - PENETRATION_MM && a.1 <= b.1 + PENETRATION_MM)
}

/// Whether the body has a share of the block: it lies in it, or it stands out of
/// it. A body that only touches the block has none.
pub(super) fn meets(body: &[Triangle], block: &[Triangle]) -> bool {
    within(body, block) || spans(body).into_iter().zip(spans(block)).all(|(a, b)| a.0 < b.1 - PENETRATION_MM && a.1 > b.0 + PENETRATION_MM)
}
