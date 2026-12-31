//! #8281: what one command did to the WCS origins anchored on a stock
//! point. [`OriginWatch::take`] notes each anchored origin and its stock
//! box before the command; after it, [`OriginWatch::moved`] lists each
//! origin that went with a changed stock and [`OriginWatch::stayed`] each
//! that a stock change left off its point. One before/after check, so
//! every path that writes a stock (the Stock page, a part move, an
//! alignment, a re-import, an agent's call, and paths added later) names
//! the origins it carried the same way.
//!
//! Provenance: our own design notes over our own WCS and stock model; no
//! vendor material.

use flecs_ecs::prelude::*;

use crate::geometry::{Aabb, Point3};
use crate::model;
use crate::schema::Name;
use crate::stock::StockShape;
use crate::setup_rehold::Rehold;
use crate::wcs_stock_anchor::{SAME_MM, WcsStockAnchor, counts, is_on};

/// One anchored origin as it stood before the command.
struct Seen {
    wcs: String,
    anchor: WcsStockAnchor,
    at: Point3,
    stock_box: Option<Aabb>,
    /// Its setup read that stock (`wcs_stock_anchor::counts`).
    counted: bool,
}

/// One origin that a stock change carried.
#[derive(Debug, Clone, PartialEq)]
pub struct OriginMove {
    /// The posted word (`G54`, or a declared setup's own offset).
    pub word: String,
    pub from: Point3,
    pub to: Point3,
    /// The anchor is a corner (X and Y off centre) of a cylinder stock's
    /// bounds, so the point lies in the air beside the cylinder.
    pub cylinder_corner: bool,
}

/// The anchored origins before a command (see the module notes), and the
/// document they were seen in: a call that replaced the document (an
/// open, a new project) carried nothing.
pub struct OriginWatch(Vec<Seen>, usize);

impl OriginWatch {
    /// Each placed WCS anchored on a stock point, with its origin and its
    /// stock's box as they stand now.
    #[must_use]
    pub fn take(world: &World) -> Self {
        let mut named = Vec::new();
        world.each_entity::<(&Name, &WcsStockAnchor)>(|_, (name, anchor)| named.push((name.0.clone(), anchor.clone())));
        named.sort_by(|a, b| a.0.cmp(&b.0));
        Self(
            named
                .into_iter()
                .filter_map(|(wcs, anchor)| {
                    let at = origin(world, &wcs)?;
                    let stock_box = model::stock_world_aabb_named(world, &anchor.stock);
                    let counted = counts(world, &wcs, &anchor, &Rehold::default());
                    Some(Seen { wcs, anchor, at, stock_box, counted })
                })
                .collect(),
            world_id(world),
        )
    }

    /// Each origin whose stock box changed since [`OriginWatch::take`]
    /// and that moved with it.
    #[must_use]
    pub fn moved(&self, world: &World) -> Vec<OriginMove> {
        self.changed(world)
            .filter_map(|(seen, now, _)| {
                let to = now?;
                (dist(seen.at, to) > SAME_MM).then(|| OriginMove {
                    word: crate::wcs_stock_anchor::posted_word(world, &seen.wcs),
                    from: seen.at,
                    to,
                    cylinder_corner: seen.anchor.cell[0] != 1 && seen.anchor.cell[1] != 1 && is_cylinder(world, &seen.anchor.stock),
                })
            })
            .collect()
    }

    /// The posted words of [`OriginWatch::moved`], for an agent's answer.
    #[must_use]
    pub fn moved_words(&self, world: &World) -> Vec<String> {
        self.moved(world).into_iter().map(|m| m.word).collect()
    }

    /// What a person is told, one line per origin: "G54 moved with the
    /// stock from X.. Y.. Z.. to X.. Y.. Z.." (in the document's unit) for
    /// each [`OriginWatch::moved`], then "G54 stayed: moved off its point"
    /// for each [`OriginWatch::stayed`]. The window's status and notice
    /// and a headless script's log say the same words.
    #[must_use]
    pub fn notes(&self, world: &World) -> Vec<String> {
        let u = crate::units::of(world);
        let xyz = |p: Point3| {
            let n = |v: f64| crate::units::len(v, u, 3);
            format!("X{} Y{} Z{}", n(p.x), n(p.y), n(p.z))
        };
        let moved = self.moved(world).into_iter().map(|m| {
            // A corner of a cylinder's bounds lies in the air.
            let bounds = if m.cylinder_corner { " (the corner of the cylinder's bounds)" } else { "" };
            format!("{} moved with the stock from {} to {}{bounds}", m.word, xyz(m.from), xyz(m.to))
        });
        let stayed = self.stayed(world).into_iter().map(|w| format!("{w} stayed: moved off its point"));
        moved.chain(stayed).collect()
    }

    /// The posted word of each origin still anchored whose stock box
    /// changed but that stayed where it was, off the point it names. An
    /// anchor on a stock its setup does not read is not named.
    #[must_use]
    pub fn stayed(&self, world: &World) -> Vec<String> {
        self.changed(world)
            .filter(|(seen, now, new)| {
                let still = model::find_by_name(world, &seen.wcs)
                    .and_then(|e| crate::wcs_stock_anchor::of_entity(world, &e))
                    .is_some_and(|a| counts(world, &seen.wcs, &a, &Rehold::default()));
                still
                    && now.is_some_and(|p| dist(seen.at, p) <= SAME_MM)
                    && new.is_none_or(|b| !is_on(&b, seen.anchor.cell, [seen.at.x, seen.at.y, seen.at.z]))
            })
            .map(|(seen, _, _)| crate::wcs_stock_anchor::posted_word(world, &seen.wcs))
            .collect()
    }

    /// (seen, origin now, stock box now) of each origin whose stock box
    /// changed, whose setup reads another stock than before, or that a turn
    /// carried with a carried stock (any placement there drops the anchor).
    fn changed<'a>(&'a self, world: &'a World) -> impl Iterator<Item = (&'a Seen, Option<Point3>, Option<Aabb>)> + 'a {
        let same_document = self.1 == world_id(world);
        self.0.iter().filter(move |_| same_document).filter_map(move |seen| {
            let new = model::stock_world_aabb_named(world, &seen.anchor.stock);
            let still = model::find_by_name(world, &seen.wcs).and_then(|e| crate::wcs_stock_anchor::of_entity(world, &e));
            let now = origin(world, &seen.wcs);
            let other = || {
                let gone = !seen.counted && now.is_some_and(|p| dist(seen.at, p) > SAME_MM);
                still.is_some_and(|a| a.same_point(&seen.anchor) && (gone || counts(world, &seen.wcs, &a, &Rehold::default()) != seen.counted))
            };
            (!same_box(seen.stock_box, new) || other()).then_some((seen, now, new))
        })
    }
}

fn world_id(world: &World) -> usize {
    world.world_ptr() as usize
}

fn origin(world: &World, wcs: &str) -> Option<Point3> {
    let e = model::find_by_name(world, wcs).filter(|e| model::is_wcs(world, e))?;
    Some(model::transform_of(world, &e)?.pos)
}

fn dist(a: Point3, b: Point3) -> f64 {
    (a.x - b.x).abs().max((a.y - b.y).abs()).max((a.z - b.z).abs())
}

fn same_box(a: Option<Aabb>, b: Option<Aabb>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => dist(a.min, b.min) <= SAME_MM && dist(a.max, b.max) <= SAME_MM,
        (None, None) => true,
        _ => false,
    }
}

fn is_cylinder(world: &World, stock: &str) -> bool {
    model::find_by_name(world, stock)
        .and_then(|e| model::stock_def_of(world, &e))
        .is_some_and(|s| matches!(s, StockShape::Cylinder { .. }))
}
