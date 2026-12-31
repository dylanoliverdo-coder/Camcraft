//! A vise that CamCraft put on the stock goes with a changed stock. The change and
//! the vises that close on the new stock are one undo step.
//!
//! - **Only a vise that stands as CamCraft placed it** (`vise_print::Fit`): its place,
//!   its sizes and its very mesh, the parallels in it, and the stock are the ones of the
//!   fit, number for number. Any other change makes it a placement of the user, whoever
//!   made it, and no door has to say so.
//! - **The stock is never refused for a vise.** A vise that cannot hold the new stock
//!   stays as it is, with its reason ([`StockInVise::stayed`]), and `seat_check` holds
//!   the post.
//! - **The window's own act.** MCP `set_stock` and scripts move no fixture.
//! - **A document that names no setup** has one stock and one set of fixtures, and they
//!   go together as in a named one.
//!
//! Provenance: our own composition of this repo's stock commands and vise refit.

use flecs_ecs::prelude::World;

use super::rehearsal::{Rehearsal, placed_in};
use super::vise_refit::{Closed, Holding, close, holdings};
use crate::commands::{BatchCommand, Command};
use crate::held_stock;
use crate::vise_print::Fit;

/// See the module.
pub struct StockInVise {
    batch: BatchCommand,
    closed: Vec<Closed>,
    stayed: Vec<(String, String)>,
    moved: Vec<String>,
}

impl StockInVise {
    /// `stock`, a planned change of the stock of `setup`, and the vises that go with
    /// it. The document stays as it is until the command runs.
    #[must_use]
    pub fn new(world: &World, setup: Option<&str>, stock: impl Command + 'static) -> Self {
        let (mut stayed, mut held) = (Vec::new(), Vec::new());
        let fitted = placed_in(world, setup).into_iter().filter(|v| v.def.fitted.is_some() && Fit::stands(world, &v.name));
        let mut fitted: Vec<String> = fitted.map(|v| v.name).collect();
        if !fitted.is_empty()
            && let Ok(Some(before)) = held_stock::standing(world, setup)
        {
            // The one that does not stand right stays, and the others are asked again.
            loop {
                match holdings(world, setup, &before, |n| fitted.iter().any(|f| f == n)) {
                    Ok(all) => {
                        held = all;
                        break;
                    }
                    Err(why) => {
                        fitted.retain(|f| *f != why.0);
                        stayed.push(why);
                    }
                }
            }
        }
        let (mut steps, closed, moved) = Self::follow(world, setup, &stock, held, &mut stayed);
        steps.insert(0, Box::new(stock));
        Self { batch: BatchCommand::new("change the stock", steps), closed, stayed, moved }
    }

    /// The steps of the vises that can go with `stock`, all together. The one at fault
    /// stays, and the others are tried again without it.
    fn follow(world: &World, setup: Option<&str>, stock: &dyn Command, mut held: Vec<Holding>, stayed: &mut Vec<(String, String)>) -> (Vec<Box<dyn Command>>, Vec<Closed>, Vec<String>) {
        while !held.is_empty() {
            let mut r = Rehearsal::of(world, setup);
            stock.apply(r.world());
            match close(&mut r, setup, &held) {
                Ok(closed) => {
                    let moved = r.moved();
                    return (r.into_steps(), closed, moved);
                }
                Err((name, why)) => {
                    held.retain(|h| h.name != name);
                    stayed.push((name, why));
                }
            }
        }
        (Vec::new(), Vec::new(), Vec::new())
    }

    /// The vises that closed on the new stock.
    #[must_use]
    pub fn closed(&self) -> &[Closed] {
        &self.closed
    }

    /// The fitted vises that did not go with the stock, and why.
    #[must_use]
    pub fn stayed(&self) -> &[(String, String)] {
        &self.stayed
    }

    /// Each fixture that the step moves or changes.
    #[must_use]
    pub fn moved(&self) -> &[String] {
        &self.moved
    }
}

impl Command for StockInVise {
    fn undo_refusal(&self) -> Option<&'static str> {
        self.batch.undo_refusal()
    }

    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

#[cfg(test)]
#[path = "vise_follow_tests.rs"]
mod tests;
