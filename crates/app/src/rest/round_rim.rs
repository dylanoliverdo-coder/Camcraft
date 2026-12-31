//! Issue #9336: the bounds of a carried stock reach the true rim of the stock.
//!
//! A grid column has material only where its centre is in the stock. Where the
//! width of the stock is no whole number of cells, or where the stock is turned
//! by an angle that is no quarter turn, the last column of a side can be air with
//! metal in it. So the box over the carried body ended inside the metal: 0.125 mm
//! for a round of 80 mm. A cutter that went past there at rapid was in metal, and
//! the job posted.
//!
//! A side of the box where the cuts took back less than one cell is read at the
//! rim of the uncut stock. The rim is exact at each turn: for a round, the circles
//! at the two ends of its turned axis; for a stock from a model, its own turned
//! vertices; for a box, its turned corners. At a sharp corner of a model the
//! columns of the uncut stock end more than one cell inside the rim, so what the
//! cuts took back of a model is measured from them. A side that the cuts took back
//! by more keeps its place. A smaller skim reads as not cut, which is the safe
//! side. The top is read in the same way where the stock ends there in an edge or
//! a point; a column whose centre is under a level top has it exact. A box at quarter
//! turns reads as before: its grid is fitted to it. The metal of a model that stands
//! between the centres is in no column at all: `unseen` reads it (#9373).
//!
//! Provenance: our own design notes (a cell-centre sample is no proof of air,
//! #6260); the extent of a tilted disc is plain geometry; no vendor material
//! consulted.

#[path = "unseen.rs"]
mod unseen;

use flecs_ecs::prelude::World;

#[path = "cut_side.rs"]
pub(in crate::rest) mod cut_side;

use super::super::copies::Seen;
use super::{Bounds, Chain, Segment, bounds_in, carried_body};
use crate::geometry::{Point3, transform_point};
use crate::stock::StockShape;
use crate::stock_sim::{CarryTurn, Columns, Dexel, TiltRead};

/// A facet of the top is level within this (mm).
const LEVEL: f64 = 1e-6;

/// The stock that the chain starts on, if its box is read out to the rim.
fn rimmed(world: &World, chain: &Chain) -> Option<StockShape> {
    let origin = crate::setup::effective(world, chain.origin());
    let shape = crate::model::stock_def_of(world, &crate::setup::stock_entity(world, origin.as_deref())?)?;
    let tilted = chain.segments.iter().any(|s| matches!(s.turn, Some(CarryTurn::Tilted(_))));
    (tilted || !matches!(shape, StockShape::Box { .. })).then_some(shape)
}

/// `p` of the first setup, through each turn of the chain.
fn carried(chain: &Chain, p: Point3) -> Point3 {
    chain.segments.iter().filter_map(|s| s.turn.as_ref()).fold(p, |p, t| t.apply(p))
}

/// The facets of the uncut stock, in the last setup.
fn facets(world: &World, chain: &Chain) -> Option<Vec<[Point3; 3]>> {
    let e = crate::setup::stock_entity(world, crate::setup::effective(world, chain.origin()).as_deref())?;
    let at = crate::model::transform_of(world, &e).unwrap_or_default();
    let there = |p: Point3| carried(chain, transform_point(p, at.pos, at.rot));
    Some(crate::model::facets_of(world, &e)?.iter().map(|t| [t.a, t.b, t.c].map(there)).collect())
}

/// The bounds of an uncut round in the last setup; `None` for each other stock.
fn round(world: &World, chain: &Chain) -> Option<Bounds> {
    let e = crate::setup::stock_entity(world, crate::setup::effective(world, chain.origin()).as_deref())?;
    let StockShape::Cylinder { diameter, height } = crate::model::stock_def_of(world, &e)? else { return None };
    let at = crate::model::transform_of(world, &e).unwrap_or_default();
    let [a, b] = [0.0, height].map(|z| carried(chain, transform_point(Point3::new(0.0, 0.0, z), at.pos, at.rot)));
    // A disc square to the unit axis `u` reaches r * sqrt(1 - u_i^2) along axis i.
    let half = |a: f64, b: f64| diameter / 2.0 * (1.0 - ((b - a) / height).powi(2)).max(0.0).sqrt();
    let (x, y, z) = (half(a.x, b.x), half(a.y, b.y), half(a.z, b.z));
    let lo = Point3::new(a.x.min(b.x) - x, a.y.min(b.y) - y, a.z.min(b.z) - z);
    let hi = Point3::new(a.x.max(b.x) + x, a.y.max(b.y) + y, a.z.max(b.z) + z);
    Some((lo, hi))
}

/// The uncut block, out to the round that it is made for. The block comes from the
/// mesh, and a lying round that is turned about its own axis has the middle of a
/// mesh side at its widest line. Each other block stays as it is.
pub(super) fn holding(world: &World, chain: &Chain, (b0, b1): Bounds) -> Bounds {
    let Some((r0, r1)) = round(world, chain) else { return (b0, b1) };
    let (low, high) = (|b: f64, r: f64| if r < b - LEVEL { r } else { b }, |b: f64, r: f64| if r > b + LEVEL { r } else { b });
    (Point3::new(low(b0.x, r0.x), low(b0.y, r0.y), low(b0.z, r0.z)), Point3::new(high(b1.x, r1.x), high(b1.y, r1.y), high(b1.z, r1.z)))
}

/// The bounds of the uncut stock in the last setup; `block` holds them.
fn rim(world: &World, chain: &Chain, (b0, b1): Bounds) -> Bounds {
    // The smaller of the two is free of the rounding of the root in `round`.
    round(world, chain).map_or((b0, b1), |(r0, r1)| {
        let lo = Point3::new(r0.x.max(b0.x), r0.y.max(b0.y), r0.z.max(b0.z));
        (lo, Point3::new(r1.x.min(b1.x), r1.y.min(b1.y), r1.z.min(b1.z)))
    })
}

/// The bounds that the columns have of the uncut stock: the chain without its
/// cuts, on the same lattice. Without them no side counts as cut back. The exact read
/// (#9351) ends further inside the rim than the covering one, so it moves more sides out.
fn seen(world: &World, chain: &Chain, min_r: f64, block: Bounds) -> Bounds {
    let segments = chain.segments.iter().map(|s| Segment { setup: s.setup.clone(), turn: s.turn, ops: Vec::new() }).collect();
    let whole = carried_body(world, &Chain { segments }, min_r, false, TiltRead::Exact);
    let (far, near) = (Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY), Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
    whole.ok().and_then(|b| bounds_in(&b.dex, block)).unwrap_or((far, near))
}

/// [`bounds_in`], out to the rim of the stock that the chain starts on. `min_r`:
/// the radius that sets the lattice of `dex`. `copies`: what each copy of a pattern
/// folder has of the stock, where `chain` is what they all have. `held`: the box that
/// holds the metal, where a side can be a face that an earlier setup cut (#9365).
pub(super) fn bounds(world: &World, chain: &Chain, copies: &[Seen], dex: &Dexel, held: Option<Bounds>, min_r: f64, block: Bounds) -> Option<Bounds> {
    let body = bounds_in(dex, block)?;
    let cell = Columns::of_grid(dex).cell();
    let cut = |body: Bounds, rim: Bounds| held.map(|h| cut_side::out(body, h, cell * 0.5, rim));
    let Some(shape) = rimmed(world, chain) else { return Some(cut(body, block).unwrap_or(body)) };
    let Some(facets) = facets(world, chain) else { return Some(block) };
    let rim = rim(world, chain, block);
    // #9351: the covering read goes up to two cells past the metal, and no metal stands past the rim.
    let (lo, hi) = cut_side::shared(body, rim);
    let body = (Point3 { z: body.0.z, ..lo }, hi);
    let level = facets.iter().any(|t| t.iter().all(|p| (p.z - rim.1.z).abs() < LEVEL));
    // No corner of a round or a box is sharp: there the columns end less than a cell inside the rim.
    let model = matches!(shape, StockShape::FromModel { .. });
    let seen = if model { seen(world, chain, min_r, block) } else { rim };
    let whole = to_rim(body, rim, seen, !level, cell);
    let whole = cut(body, rim).map_or(whole, |c| cut_side::both(whole, c));
    Some(if model { unseen::reach(world, chain, copies, min_r, &facets, whole, block) } else { whole })
}

/// Each side of `body` at `rim`, where it ends less than `cell` inside what the
/// columns have of the uncut stock (`seen`); the top also, if the stock ends there
/// in an `edge`.
fn to_rim((lo, hi): Bounds, (r0, r1): Bounds, (s0, s1): Bounds, edge: bool, cell: f64) -> Bounds {
    let side = |at: f64, rim: f64, seen: f64| if (at - rim).abs() < cell + (rim - seen).abs() { rim } else { at };
    let top = if edge { side(hi.z, r1.z, s1.z) } else { hi.z };
    (Point3::new(side(lo.x, r0.x, s0.x), side(lo.y, r0.y, s0.y), lo.z), Point3::new(side(hi.x, r1.x, s1.x), side(hi.y, r1.y, s1.y), top))
}

/// The salt of a chain whose box is read out to the rim: a path that was judged
/// against the short box reads Stale one time (the #3704 law). No other chain
/// has it, and no operation whose stock comes from its own setup.
pub(super) fn write_salt(world: &World, chain: &Chain, h: &mut impl std::hash::Hasher) {
    cut_side::write_salt(chain, h); // First: a plain box at quarter turns has a cut side too.
    if skip_salt() || !chain.crosses() {
        return;
    }
    let Some(shape) = rimmed(world, chain) else { return };
    h.write(b"carried-round-rim-9336");
    if matches!(shape, StockShape::FromModel { .. }) && !skip_unseen_salt() {
        h.write(b"carried-model-unseen-9373");
        if !skip_strip_salt() {
            h.write(b"carried-model-strip-9406");
            if !skip_round_cut_salt() {
                h.write(b"carried-model-round-cut-9460");
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RIM_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9373 alone.
    static SKIP_UNSEEN_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9406 and #9415 alone.
    static SKIP_STRIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9460 alone.
    static SKIP_ROUND_CUT_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RIM_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_unseen_salt() -> bool {
    SKIP_UNSEEN_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_unseen_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_strip_salt() -> bool {
    SKIP_STRIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_strip_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_round_cut_salt() -> bool {
    SKIP_ROUND_CUT_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_round_cut_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "round_rim_tests.rs"]
mod tests;
