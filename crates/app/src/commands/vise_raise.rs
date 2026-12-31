//! The stock raised in a vise: its top stands a typed height over the jaws. A pair
//! of parallels goes under it, or the pair that is there gets the new height, and
//! the vise goes down to suit. One undo step.
//!
//! - **The stock stays where it is.** The part, its work zero and its operations do
//!   not move: the vise and the parallels do.
//! - **Only a pair that CamCraft made for this vise** is changed or taken out
//!   (`vise_refit::own_steel`). Each other thing that reaches into the room between the
//!   jaws, or that a second vise has too, stops the step by its name. So does one that the
//!   vise would only reach on its way down or up.
//! - **The height that the vise floor gives** takes the pair out again, with the delete
//!   that the user has: a model that a stock or an operation names stays.
//! - **On what the stock lies**, before and after, is said by the seat check
//!   (`seat_check::facts`), or by nobody.
//! - **Refused by name**: a vise with an imported shape (`accessory::fit_under_stock`), a
//!   lower height than on the floor, a grip-jaw vise, a pair
//!   that does not fit between the jaws, and each result that
//!   is not right as a whole setup (`rehearsal`).
//!
//! Provenance: our own composition of the parallels fit (`accessory`) and the
//! fixture commands; parallels under a part in a vise are public shop practice.

use flecs_ecs::prelude::World;

use super::accessory::fit_under_stock;
use super::rehearsal::{Placed, Rehearsal, placed_in};
use super::vise_refit::own_steel;
use crate::accessory::Accessory;
use crate::commands::{AccessoryPlacement, BatchCommand, Command, CommandError, DeleteEntity, InsertAccessory, MoveFixture, SetAccessory};
use crate::held_stock::{self, Plan, TOL};
use crate::seat_check::facts::{On, ViseFact, vise_facts};

/// See the module.
pub struct RaiseInVise {
    batch: BatchCommand,
    height: Option<f64>,
    now: Option<On>,
    was: Option<On>,
    moved: Vec<String>,
}

impl RaiseInVise {
    /// Stand the top of the stock of `setup` `above` mm over the jaws of `vise`.
    pub fn new(world: &World, setup: Option<&str>, vise: &str, above: f64) -> Result<Self, CommandError> {
        let placed = placed_in(world, setup);
        let v = placed.iter().find(|p| p.name == vise).ok_or_else(|| CommandError::NotFound(vise.to_owned()))?;
        let refused = |why: &str| CommandError::Invalid(format!("'{vise}': {why}"));
        let p = v.def.vise.as_ref().ok_or_else(|| refused("is not a built-in vise"))?;
        Plan::of(&v.at).ok_or_else(|| refused("is tilted: stand it upright first"))?;
        let facts = vise_facts(world, setup);
        let fact = facts.iter().find(|f| f.vise == vise).ok_or_else(|| refused("is not in this setup"))?;
        let own = own_steel(world, &facts, fact).map_err(CommandError::Invalid)?;
        let bars = |o: &&Placed| own.as_deref() == Some(o.name.as_str()) && matches!(o.def.accessory, Some(Accessory::Parallels { .. }));
        let pair = placed.iter().find(bars);
        if let Some(other) = own.as_deref().filter(|_| pair.is_none()) {
            return Err(refused(&format!("'{other}' stands in it: take it out first")));
        }
        let lies = |f: &ViseFact| f.sound().map(|s| s.on.clone());
        let was = lies(fact);
        let mut r = Rehearsal::of(world, setup);
        let (label, height) = match pair {
            None => {
                let params = Accessory::default_of("parallels").ok_or_else(|| refused("no parallels are known"))?;
                let to = AccessoryPlacement::UnderStockInVise { vise: vise.to_owned(), above };
                let insert = InsertAccessory::new(world, &params, setup, to)?;
                let height = height_of(insert.params());
                r.run(insert);
                ("raise the stock on parallels", height)
            }
            Some(pair) => {
                // On the floor of the vise again: the pair goes.
                let stock = held_stock::box_to_hold(world, setup, "the vise to").map_err(|e| refused(e.message()))?;
                if p.seat_height() == 0.0 && (above - (stock.max.z - stock.min.z - p.jaw_height)).abs() <= TOL {
                    let mut at = v.at;
                    at.pos.z = stock.min.z;
                    // It keeps the count of its mesh, so that an undo gives the very same one back.
                    r.run(DeleteEntity::unreferenced(world, &pair.name)?);
                    r.run(MoveFixture::locating(r.world(), vise, at)?);
                    ("put the stock on the vise floor", None)
                } else {
                    let params = pair.def.accessory.as_ref().ok_or_else(|| refused("no parallels stand in it"))?;
                    let (fitted, at, lift) = fit_under_stock(world, params, setup, vise, above)?;
                    let height = height_of(Some(&fitted));
                    r.run(SetAccessory::new(world, &pair.name, fitted)?);
                    r.run(MoveFixture::locating(r.world(), &pair.name, at)?);
                    if let Some(lift) = lift {
                        if let Some(jaws) = lift.jaws {
                            r.run(jaws);
                        }
                        r.run(lift.drop);
                    }
                    ("raise the stock on parallels", height)
                }
            }
        };
        let vises = [vise.to_owned()];
        r.settle(&vises);
        if let Some((_, why)) = r.wrong(&vises) {
            return Err(CommandError::Invalid(format!("the stock would not stand right in '{vise}': {why}")));
        }
        let now = vise_facts(r.world(), setup).iter().find(|f| f.vise == vise).and_then(lies);
        let moved = r.moved();
        Ok(Self { batch: BatchCommand::new(label, r.into_steps()), height, now, was, moved })
    }

    /// How high the parallels in the vise then are; `None` without a pair.
    #[must_use]
    pub fn height(&self) -> Option<f64> {
        self.height
    }

    /// On what the stock then lies, by the seat check; `None` when it does not say so.
    #[must_use]
    pub fn now(&self) -> Option<&On> {
        self.now.as_ref()
    }

    /// On what the stock lay before; `None` when the seat check does not say so.
    #[must_use]
    pub fn was(&self) -> Option<&On> {
        self.was.as_ref()
    }

    /// Each fixture that the step moves, changes, puts in or takes out.
    #[must_use]
    pub fn moved(&self) -> &[String] {
        &self.moved
    }
}

fn height_of(a: Option<&Accessory>) -> Option<f64> {
    match a {
        Some(Accessory::Parallels { height, .. }) => Some(*height),
        _ => None,
    }
}

impl Command for RaiseInVise {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

#[cfg(test)]
#[path = "vise_raise_tests.rs"]
mod tests;
