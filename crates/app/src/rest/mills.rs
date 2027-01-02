//! Flat end mills ahead of a hole cycle in a setup (#9907), split from
//! `rest/pilots.rs` for AGENTS.md's 400-line limit.
//!
//! Provenance: our own design over `rest::ahead` and `rest::copies`; no vendor
//! implementation inspected.

use super::ahead::{Ahead, ahead_of};
use super::copies::{MOST_MOVES, Placing, moved, sub};
use crate::cl::Move;
use flecs_ecs::prelude::World;

/// A flat end mill ahead in the setup: its radius and its cut moves (#9907).
#[derive(Debug, Clone)]
pub struct MillAhead {
    pub radius: f64,
    pub moves: Vec<Move>,
}

/// The flat end mills ahead of an operation, and what each copy of a pattern folder sees of them (#9907, #9212).
pub struct MillsAhead {
    common: Vec<MillAhead>,
    copies: Vec<Vec<MillAhead>>,
}

impl MillsAhead {
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        let ahead = flat_mills_in(world, name, setup);
        let copies = Placing::of(world, name).map_or_else(Vec::new, |p| mills_at_places(&p, &ahead));
        let common = if copies.is_empty() {
            ahead.into_iter().map(|a| MillAhead { radius: a.radius, moves: a.moves }).collect()
        } else {
            Vec::new()
        };
        Self { common, copies }
    }

    pub(crate) fn none() -> Self {
        Self { common: Vec::new(), copies: Vec::new() }
    }

    /// Drop all mill credits (used under a WCS yaw where moves are not transformed into `W_gen`).
    pub(crate) fn clear(&mut self) {
        self.common.clear();
        self.copies.clear();
    }

    /// The flat end mills seen at place `index` (`patterned` matches [`super::DrillsAhead::folded`]).
    pub(crate) fn for_place(&self, index: usize, patterned: bool) -> &[MillAhead] {
        if patterned {
            self.copies.get(index).map_or(&[], Vec::as_slice)
        } else if index == 0 {
            &self.common
        } else {
            &[]
        }
    }
}

/// Every milling operation ahead of `name` in its setup that has cut with
/// a flat end mill: no ball, no corner, no cone, no form (#9907). The hole
/// cycles belong to [`super::drills_ahead`].
pub fn mills_ahead(world: &World, name: &str, setup: Option<&str>) -> Vec<MillAhead> {
    flat_mills_in(world, name, setup)
        .into_iter()
        .map(|a| MillAhead { radius: a.radius, moves: a.moves })
        .collect()
}

fn flat_mills_in(world: &World, name: &str, setup: Option<&str>) -> Vec<Ahead> {
    ahead_of(world, name, setup, true)
        .into_iter()
        .filter(|a| {
            a.cut
                && a.flat_mill
                && a.kind != crate::operation::OpType::Drill
                && a.kind.info().family() == crate::operation::Family::Mill
                && a.radius > 0.0
                && !a.ball
                && a.cone.is_none()
                && a.corner.is_none_or(|c| c == 0.0)
                && a.tip.is_none()
                && a.nose.is_none()
        })
        .collect()
}

/// Flat end mills as each copy of a pattern folder sees them (#9907, #9212).
/// Keeps each mill's exact radius (never widened by rounding) and drops copies
/// past [`MOST_MOVES`] so the bore check stays conservative.
fn mills_at_places(p: &Placing, mills: &[Ahead]) -> Vec<Vec<MillAhead>> {
    let work: usize = mills.iter().map(|a| a.moves.len() * p.places(a).len()).sum();
    let read = work.saturating_mul(p.own.len()) <= MOST_MOVES;
    p.own
        .iter()
        .map(|(_, c)| {
            if !read && *c != [0.0; 3] {
                return Vec::new();
            }
            let first = *c == [0.0; 3];
            mills
                .iter()
                .flat_map(|a| {
                    let places = if first || p.with(a) { vec![*c] } else { p.places(a) };
                    places
                        .into_iter()
                        .filter_map(|s| moved(a, sub(s, *c)).map(|m| MillAhead { radius: a.radius, moves: m.moves }))
                        .collect::<Vec<_>>()
                })
                .collect()
        })
        .collect()
}
