//! #8281: the stock a setup will start from once a command has written the
//! holds it plans. A command that turns a part, or places one setup
//! relative to another, can change the #317 rule's answer
//! ([`crate::setup_stock::implicit`]): a setup that read its own block then
//! takes what the setup before it leaves, or the other way round. The
//! origins that go with a changed stock (`commands::wcs_follow_stock`) are
//! decided on the setup as the command leaves it.
//!
//! Provenance: our own reading of our own setup rules (#316, #317, #320);
//! no vendor material.

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Triangle};
use crate::schema::Location;
use crate::model::placed_facets_aabb;
use crate::setup_align::{compose, inverse, stored};
use crate::setup_stock::StockSource;

/// The holds one command writes; the default writes none, so it reads the
/// document as it stands.
#[derive(Default)]
pub struct Rehold<'a> {
    /// Each setup whose part alignment changes, with the new alignment.
    pub turned: Vec<(&'a str, Option<Location>)>,
    /// (setup, parent): the setup the command places relative to another,
    /// or, with no parent, the one it unlinks.
    pub linked: Option<(&'a str, Option<&'a str>)>,
    /// (setup, source): the stock source the command picks.
    pub picked: Option<(&'a str, StockSource)>,
    /// The setup the command deletes.
    pub removed: Option<&'a str>,
    /// (entity name, facets, placement) of each stock the command writes,
    /// in the frame its setup holds after the command.
    pub stocks: Vec<(&'a str, &'a [Triangle], Location)>,
}

impl Rehold<'_> {
    fn alignment(&self, world: &World, setup: &str) -> Option<Location> {
        match self.turned.iter().find(|(n, _)| *n == setup) {
            Some((_, next)) => *next,
            None => stored(world, setup),
        }
    }

    fn parent(&self, world: &World, setup: &str) -> Option<String> {
        match self.linked {
            Some((n, parent)) if n == setup => parent.map(str::to_owned),
            _ => crate::setup_relative::relative_to(world, setup),
        }
    }

    /// The setup that stands before `setup` once the command is written.
    fn previous(&self, world: &World, setup: &str) -> Option<String> {
        let names: Vec<String> = crate::setup::names(world).into_iter().filter(|n| self.removed != Some(n.as_str())).collect();
        let i = names.iter().position(|n| n == setup)?;
        names.get(i.checked_sub(1)?).cloned()
    }

    /// [`crate::setup_stock::effective`] as the command leaves it.
    #[must_use]
    pub fn source(&self, world: &World, setup: &str) -> Option<StockSource> {
        let prev = self.previous(world, setup)?;
        let picked = self.picked.filter(|(n, _)| *n == setup).map(|(_, s)| s);
        if let Some(picked) = picked.or_else(|| crate::setup_stock::stored(world, setup)) {
            return Some(picked);
        }
        let linked = self.parent(world, setup).as_deref() == Some(prev.as_str());
        Some(if linked || self.new_hold(world, setup) { StockSource::FromPrevious } else { StockSource::Own })
    }

    /// Whether `setup` holds the part another way than the setup before it:
    /// its own stock is then a new block, not a clip of what stands (#320).
    #[must_use]
    pub fn new_hold(&self, world: &World, setup: &str) -> bool {
        self.previous(world, setup)
            .is_some_and(|prev| !crate::setup_relative::same(self.alignment(world, &prev), self.alignment(world, setup)))
    }

    /// Whether `setup` starts from its own stock block.
    #[must_use]
    pub fn reads_own(&self, world: &World, setup: &str) -> bool {
        self.source(world, setup) != Some(StockSource::FromPrevious)
    }

    /// The box of the stock entity `stock` placed by `by`.
    fn stock_box(&self, world: &World, stock: &str, by: Location) -> Option<Aabb> {
        if let Some((_, tris, at)) = self.stocks.iter().find(|(n, ..)| *n == stock) {
            return placed_facets_aabb(tris, compose(by, *at));
        }
        let entity = crate::model::find_by_name(world, stock).filter(|e| crate::model::is_stock(world, e))?;
        placed_facets_aabb(&crate::model::world_facets(world, &entity)?, by)
    }

    /// The box of the stock entity `stock` in the frame of its own setup.
    #[must_use]
    pub fn own_block(&self, world: &World, stock: &str) -> Option<Aabb> {
        self.stock_box(world, stock, Location::default())
    }

    /// The uncut block that the setups before `setup` leave it: the block of
    /// the nearest of them that starts from its own stock, where `setup`
    /// holds it after the command. `None` when there is no such block.
    #[must_use]
    pub fn standing_block(&self, world: &World, setup: &str) -> Option<Aabb> {
        let mut from = self.previous(world, setup)?;
        while !self.reads_own(world, &from) {
            from = self.previous(world, &from)?;
        }
        let out = inverse(self.alignment(world, &from).unwrap_or_default());
        let by = compose(self.alignment(world, setup).unwrap_or_default(), out);
        self.stock_box(world, &crate::setup::stock_entity_name(world, Some(&from)), by)
    }
}
