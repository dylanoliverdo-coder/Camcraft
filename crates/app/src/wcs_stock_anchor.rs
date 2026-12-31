//! #8281: a WCS origin placed on one of the 27 points of the stock box
//! remembers that point ([`WcsStockAnchor`]), so a later change of the
//! stock moves the origin with it (`commands::wcs_follow_stock`, in the
//! undo step of the stock change) while its setup reads that stock
//! ([`counts`]). An origin typed, picked or placed any other way has no
//! anchor and stays.
//! This module reads and writes the anchor and turns its point words.
//!
//! Provenance: our own design notes over our own WCS and stock model; no
//! vendor material.

use flecs_ecs::prelude::*;

use crate::geometry::Aabb;
use crate::setup_rehold::Rehold;

/// The stock box point a WCS origin was placed on - the stock entity and
/// the low (0), centre (1) or high (2) index on each axis, as
/// `model::anchor_point` reads them. Rides the `Wcs` entity beside its
/// `Location`; a stock change moves an anchored origin to the same point
/// of the new box. Absent is a fixed origin (typed, picked, every older
/// file).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct WcsStockAnchor {
    pub stock: String,
    pub cell: [u8; 3],
    /// Where the user placed the origin, before any stock took it along. Back
    /// from a carried stock onto its own block, it goes there when the corner
    /// of that block is further off the material (`commands::wcs_follow_stock`).
    /// `None` while it stands there.
    pub placed: Option<[f64; 3]>,
}

impl WcsStockAnchor {
    /// The point `cell` of `stock`, for an origin that is placed on it.
    #[must_use]
    pub fn on(stock: String, cell: [u8; 3]) -> Self {
        Self { stock, cell, placed: None }
    }

    /// Whether both name the same point of the same stock.
    #[must_use]
    pub fn same_point(&self, other: &Self) -> bool {
        self.stock == other.stock && self.cell == other.cell
    }
}

/// How far apart, in mm, an origin and an anchor point can be and still
/// count as "the origin is on that point" (the commands store the point
/// as computed, so a real match is exact to the last bits).
pub const SAME_MM: f64 = 1e-6;

/// The anchor of a WCS entity, if its origin was placed on a stock point.
#[must_use]
pub fn of_entity(world: &World, entity: &Entity) -> Option<WcsStockAnchor> {
    entity.entity_view(world).try_get::<&WcsStockAnchor>(Clone::clone)
}

/// The anchor of a setup's WCS as declared (`None`: the active setup).
#[must_use]
pub fn of_setup(world: &World, declared: Option<&str>) -> Option<WcsStockAnchor> {
    crate::setup::wcs_entity(world, declared).and_then(|e| of_entity(world, &e))
}

/// Write the anchor on a WCS entity: `None` removes it, so a fixed origin
/// is stored as absent (what every older file holds).
pub fn set(world: &World, entity: &Entity, anchor: Option<&WcsStockAnchor>) {
    let view = entity.entity_view(world);
    match anchor {
        Some(a) => {
            view.set(a.clone());
        }
        None => {
            view.remove(world.component::<WcsStockAnchor>());
        }
    }
}

/// The point of `cell` on box `b` (`model::anchor_point` with the stored
/// indices).
#[must_use]
pub fn point(b: &Aabb, cell: [u8; 3]) -> [f64; 3] {
    crate::model::anchor_point(b, cell.map(usize::from))
}

/// The cell of three axis indices, each 0 (low), 1 (centre) or 2 (high);
/// `None` for any other index.
#[must_use]
pub fn cell(index: [usize; 3]) -> Option<[u8; 3]> {
    let mut out = [0u8; 3];
    for (o, i) in out.iter_mut().zip(index) {
        *o = u8::try_from(i).ok().filter(|v| *v <= 2)?;
    }
    Some(out)
}

/// The index of a stock point word of MCP `set_wcs`: "min" 0, "center"
/// 1, "max" 2.
#[must_use]
pub fn index_of_word(word: &str) -> Option<u8> {
    match word {
        "min" => Some(0),
        "center" => Some(1),
        "max" => Some(2),
        _ => None,
    }
}

/// The cell of three MCP stock point words (x, y, z); `None` when any
/// word is missing or not "min", "center" or "max".
#[must_use]
pub fn cell_of_words(words: [Option<&str>; 3]) -> Option<[u8; 3]> {
    let [x, y, z] = words.map(|w| w.and_then(index_of_word));
    Some([x?, y?, z?])
}

/// Whether `at` is on `cell` of box `b`.
#[must_use]
pub fn is_on(b: &Aabb, cell: [u8; 3], at: [f64; 3]) -> bool {
    point(b, cell).iter().zip(at).all(|(p, a)| (p - a).abs() <= SAME_MM)
}

/// Whether the anchor of the WCS entity `wcs` counts once a command has
/// written the holds `after`: each setup that places its zero with that WCS
/// starts from the stock the anchor names, as its own. A setup that takes
/// what an earlier setup leaves does not read its own block, so its origin
/// is a fixed one until it reads that block again.
#[must_use]
pub fn counts(world: &World, wcs: &str, anchor: &WcsStockAnchor, after: &Rehold) -> bool {
    let names = crate::setup::names(world);
    let reads = |setup: Option<&str>| {
        setup.is_none_or(|n| after.reads_own(world, n)) && crate::setup::stock_entity_name(world, setup) == anchor.stock
    };
    if names.is_empty() {
        return reads(None);
    }
    let mut placed = names.iter().map(|n| Some(n.as_str())).filter(|s| crate::setup::wcs_entity_name(world, *s) == wcs).peekable();
    placed.peek().is_some() && placed.all(reads)
}

/// Whether `anchor`, held by the WCS entity `wcs`, counts ([`counts`]) and
/// `at` is on the point it names of its stock's box as it stands now
/// (`false` when that stock has no box).
#[must_use]
pub fn holds(world: &World, wcs: &str, anchor: &WcsStockAnchor, at: [f64; 3]) -> bool {
    counts(world, wcs, anchor, &Rehold::default())
        && crate::model::stock_world_aabb_named(world, &anchor.stock).is_some_and(|b| is_on(&b, anchor.cell, at))
}

/// #8438: whether `setup` (`None`: the active one) reads its corners from
/// its own stock box. A setup that takes what an earlier setup leaves
/// reads the carried material (`crate::stock_corner::read`), which is
/// no stock box an anchor can follow, so an origin placed on its corner
/// is a fixed origin.
#[must_use]
pub fn reads_own_stock(world: &World, setup: Option<&str>) -> bool {
    let name = setup.map(str::to_owned).or_else(|| crate::setup::active(world));
    name.is_none_or(|n| Rehold::default().reads_own(world, &n))
}

/// The word the post writes for the WCS entity `wcs` (`G57`, or a
/// declared setup's own offset), for the status line; the entity name
/// when no setup places that WCS.
#[must_use]
pub fn posted_word(world: &World, wcs: &str) -> String {
    let declared = crate::setup::names(world);
    std::iter::once(None)
        .chain(declared.iter().map(|n| Some(n.as_str())))
        .find(|s| crate::setup::wcs_entity_name(world, *s) == wcs)
        .map_or_else(|| wcs.trim_end_matches("/WCS").to_owned(), |s| crate::setup::wcs_name(world, s))
}

#[cfg(test)]
mod tests {
    use super::{cell, cell_of_words, index_of_word};

    #[test]
    fn a_cell_takes_three_indices_up_to_two() {
        assert_eq!(cell([0, 1, 2]), Some([0, 1, 2]));
        assert_eq!(cell([0, 3, 2]), None, "3 is not an index");
        assert_eq!(["min", "center", "max", "mid"].map(index_of_word), [Some(0), Some(1), Some(2), None]);
        assert_eq!(cell_of_words([Some("min"), Some("center"), Some("max")]), Some([0, 1, 2]));
        assert_eq!(cell_of_words([Some("min"), None, Some("max")]), None, "a missing word");
        assert_eq!(cell_of_words([Some("min"), Some("mid"), Some("max")]), None, "an unknown word");
    }
}
