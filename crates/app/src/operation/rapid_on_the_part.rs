//! Which copies of a path, and which places of other folders, stand on the part that earlier setups cut (#9319, #9809).
//!
//! - Where the stock is carried, it has those cuts itself, and the part as they left it is the only proof.
//! - Behind an own stock in the same hold the part has the cuts too, but the setup declares a stock that does not show them. That one
//!   must agree: it can be smaller than the block that was put on the table, and a cut before it never frees a place.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::rapid_copies::{MOST_OTHERS, V};
use crate::rest::{BehindClip, OnePart};

/// Does it surely stand on the part of the first place?
#[derive(Clone)]
pub(super) struct OnThePart {
    /// For each copy.
    pub(super) copies: Vec<bool>,
    /// For each place of another folder.
    pub(super) others: Vec<bool>,
    /// The stock has the cuts itself. Else the declared one must agree.
    pub(super) alone: bool,
}

impl OnThePart {
    /// For the operation in its setup. None where no earlier setup cut the part, or too little to matter: its uncut shape decides then.
    /// In a carried stock the proved ones go out of `others`.
    pub(super) fn of(world: &World, (name, setup): (&str, Option<&str>), places: &[(u32, V)], others: &mut Option<Vec<V>>, behind: &BehindClip, boxed: bool) -> Option<Self> {
        if !boxed && !crate::rest::cuts_behind(world, name, setup) {
            return None;
        }
        let part = Some(OnePart::of(world, name, setup)).filter(OnePart::is_cut)?;
        let on = |c: &V| behind.one_block(*c) && part.holds(*c, || false);
        let alone = boxed && crate::rest::cut_before(world, name, setup);
        // Too many of them stay whole: they are not read, but how high they stand is.
        let mut known = Vec::new();
        if let Some(others) = others.as_mut().filter(|o| o.len() <= MOST_OTHERS) {
            if alone {
                others.retain(|c| !on(c));
            } else {
                known = others.iter().map(on).collect();
            }
        }
        Some(Self { copies: places.iter().map(|(_, c)| on(c)).collect(), others: known, alone })
    }
}
