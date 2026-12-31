//! The stock that a setup takes over, as the gate reads its fixtures against it (#10010).
//!
//! The rest chain stops at a clip and reads the uncut block there. The program simulation can bring in another
//! body: with cuts of a setup before, or with metal beside that block ([`Program::way`]).
//!
//! - **The chain is asked first, and its hold stands.**
//! - **Where the chain is clear, the real body is asked too, each time.** No box answers in its place: the gate holds
//!   steel some cells away from a body too (#8503), and a box does not say what the simulation refuses.
//! - **A real body that cannot be read holds the post** by name. It is never left out.
//!
//! Provenance: our own design.

use std::cell::OnceCell;
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::FIXTURE_HOLD_NOT_JUDGED;
use crate::held_stock::{Program, Way, fits};
use crate::setup_stock;
use crate::stock_sim::Body;

pub(super) struct Stock<'a> {
    program: &'a Program<'a>,
    setup: String,
    chain: Option<(String, Arc<Body>)>,
    /// The setup before: it leaves the real body.
    from: String,
    way: OnceCell<Way>,
    real: OnceCell<Result<Option<Arc<Body>>, String>>,
}

impl<'a> Stock<'a> {
    /// The stock that comes into `setup` before its operation `name`; `None` where the carry is refused: each
    /// operation of the setup refuses then.
    pub(super) fn of(program: &'a Program<'a>, name: &str, setup: Option<&str>, tool_r: f64) -> Option<Self> {
        let chain = crate::rest::entered_body(program.world, name, setup, tool_r).ok()?;
        // With no declared setup there is one hold: no chain crosses, and no stock is taken over.
        let setup = setup.unwrap_or_default().to_owned();
        let from = setup_stock::previous(program.world, &setup).unwrap_or_default();
        Some(Self { program, setup, chain, from, way: OnceCell::new(), real: OnceCell::new() })
    }

    fn way(&self) -> &Way {
        self.way.get_or_init(|| if self.setup.is_empty() { Way::InTheChain } else { self.program.way(&self.setup, self.chain.as_ref().map(|c| c.0.as_str())) })
    }

    /// The real body, where the chain does not have it.
    fn real(&self) -> Result<Option<&Body>, &str> {
        match self.way() {
            Way::Real(start) => self.real.get_or_init(|| self.program.body(&self.setup, start)).as_ref().map(|b| b.as_deref()).map_err(String::as_str),
            Way::Unknown(why) => Err(why),
            Way::InTheChain => Ok(None),
        }
    }

    /// What `judge` says of `fixture`, the body that it read, and the setup that leaves it.
    /// `clear`: no steel stands in it. `None`: the setup takes no cut stock over.
    ///
    /// # Errors
    /// The real body cannot be read: the line for `fixture`.
    pub(super) fn read<T>(
        &self, fixture: &str, mut judge: impl FnMut(&Body) -> T, clear: impl Fn(&T) -> bool,
    ) -> Option<Result<(T, &Body, &str), String>> {
        let said = self.chain.as_ref().map(|(origin, body)| (judge(body), &**body, origin.as_str()));
        if said.as_ref().is_some_and(|s| !clear(&s.0)) {
            return said.map(Ok);
        }
        match self.real() {
            Ok(None) => said.map(Ok),
            Ok(Some(body)) => Some(Ok((judge(body), body, self.from.as_str()))),
            Err(why) => Some(Err(format!(
                "setup '{}': fixture '{fixture}' {FIXTURE_HOLD_NOT_JUDGED} setup '{}': {why} - the post is held; give '{0}' its own stock",
                self.setup, self.from
            ))),
        }
    }

    /// The way out of a hold by the chain, `body`, where the real body is clear: the setup of that block takes the
    /// part over, and the chain goes through it. Empty where there is none.
    pub(super) fn way_out(&self, body: &Body, clear: impl FnOnce(&Body) -> bool) -> String {
        let way = || {
            let world = self.program.world;
            let (origin, _) = self.chain.as_ref().filter(|c| std::ptr::eq(&*c.1, body))?;
            let before = setup_stock::previous(world, origin)?;
            let real = self.real().ok().flatten()?;
            if setup_stock::carry_refusal(world, origin).is_some() || !clear(real) {
                return None;
            }
            // A setup that takes a stock over and states a larger one is held too (#9239).
            let larger = setup_stock::has_declared_stock(world, Some(origin)) && !fits(world, origin, &before).unwrap_or(false);
            let first = if larger { format!("set the stock of '{origin}' to the one of '{before}', and ") } else { String::new() };
            Some(format!("; if '{origin}' holds the part of '{before}', {first}let '{origin}' take what '{before}' leaves behind"))
        };
        way().unwrap_or_default()
    }
}

/// Is `clear` true of the stock that comes into `setup`, as far as it can be read? Where somebody picked a block on
/// the way, the simulation can have another body than the check (#9854). Then it is asked of both. An operation before that
/// block with no path yet has no body: the post names it, and the answer is asked again with its path.
pub(super) fn is_clear(world: &World, setup: &str, clear: impl Fn(&Body) -> bool) -> bool {
    let program = Program::by_the_tools(world);
    let Way::Real(start) = program.way(setup, None) else { return false };
    program.body(setup, &start).ok().flatten().is_some_and(|b| clear(&b))
        && (!start.picked || program.incoming(setup).is_ok_and(|b| b.is_none_or(|b| clear(&b))))
}
