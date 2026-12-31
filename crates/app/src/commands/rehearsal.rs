//! A step of several commands, tried out on a twin of the document
//! (`document_copy::twin`) and judged there as a whole setup. The document sees it only
//! when it is right: a refused step leaves nothing behind.
//!
//! - **Each command is built on the twin as the commands before it left it.**
//! - **No two fixtures in one space.** Two that stand clear of each other before the
//!   step stand clear after it. Two that overlap already are the user's own.
//! - **No vise comes over a thing that was not in it** ([`Rehearsal::wrong`]), also where the
//!   two shared a space before: the step would double the parallels, or count steel of the
//!   user as its own. The step stops at it by name.
//! - **The seat check has the last word** ([`Rehearsal::wrong`]): a vise that the step
//!   moves holds the stock, and nothing holds the post there. What the check cannot
//!   judge (a look at the machine) is asked after the step, as before it.
//! - **What moved is read from the result** ([`Rehearsal::moved`]), so that a message
//!   can name every fixture.
//!
//! Provenance: our own composition of this repo's document twin, clash and seat check.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::document_copy::twin;
use crate::fixture_clash::{Solid, meet, place};
use crate::geometry::Triangle;
use crate::schema::{FixtureDef, Location};
use crate::seat_check::facts::{ViseFact, vise_facts};
use crate::vise_print::{Fit, Marks};
use crate::{fixture, model, vise_print};

type Steps = Vec<Box<dyn Command>>;

/// A fixture of the setup, as it stands.
#[derive(Clone)]
pub(super) struct Placed {
    pub name: String,
    pub def: FixtureDef,
    /// Its sizes are true of it (`vise_print::built_in`).
    pub built: bool,
    pub at: Location,
    mesh: Arc<[Triangle]>,
}

impl Placed {
    fn same(&self, o: &Self) -> bool {
        self.at == o.at && self.def.plate.mount == o.def.plate.mount && self.def.vise == o.def.vise && self.def.accessory == o.def.accessory && self.mesh[..] == o.mesh[..]
    }

    fn body(&self) -> Vec<Triangle> {
        self.mesh.iter().map(|t| place(*t, self.at)).collect()
    }
}

/// The fixtures of `setup`, as they stand.
pub(super) fn placed_in(world: &World, setup: Option<&str>) -> Vec<Placed> {
    let read = |(name, e)| {
        let (at, mesh) = (model::transform_of(world, &e).unwrap_or_default(), model::facets_of(world, &e).unwrap_or_default());
        Some(Placed { name, def: fixture::def_of(world, &e)?, built: vise_print::built_in(world, &e), at, mesh })
    };
    fixture::tagged(world, setup).into_iter().filter_map(read).collect()
}

/// See the module.
pub(super) struct Rehearsal {
    twin: World,
    setup: Option<String>,
    before: Vec<Placed>,
    /// The vises that stood as CamCraft placed them.
    fitted: Vec<String>,
    /// The steel that was CamCraft's before the step, each with its vise.
    made: Vec<(String, String)>,
    /// What each vise had between its jaws before the step.
    within: Vec<(String, Vec<String>)>,
    steps: Steps,
}

impl Rehearsal {
    pub(super) fn of(world: &World, setup: Option<&str>) -> Self {
        let before = placed_in(world, setup);
        let fitted = before.iter().filter(|p| p.def.fitted.is_some() && Fit::stands(world, &p.name)).map(|p| p.name.clone()).collect();
        let marked = |vise: bool| before.iter().filter(move |p| p.def.fitted.is_some() && p.def.vise.is_some() == vise).map(|p| p.name.as_str());
        let of = |v: &str| marked(false).filter(|n| vise_print::owns(world, v, n)).map(|n| (v.to_owned(), n.to_owned())).collect::<Vec<_>>();
        let made = marked(true).flat_map(of).collect();
        let within = vise_facts(world, setup).into_iter().map(|f| (f.vise, f.steel)).collect();
        Self { twin: twin::of_the_holds(world), setup: setup.map(str::to_owned), before, fitted, made, within, steps: Vec::new() }
    }

    /// The document as the steps so far leave it.
    pub(super) fn world(&self) -> &World {
        &self.twin
    }

    /// Add one step.
    pub(super) fn run(&mut self, command: impl Command + 'static) {
        command.apply(&self.twin);
        self.steps.push(Box::new(command));
    }

    /// The fixtures that stand, look or are there in another way than before the step.
    pub(super) fn moved(&self) -> Vec<String> {
        let now = placed_in(&self.twin, self.setup.as_deref());
        let was = |n: &str| self.before.iter().find(|p| p.name == n);
        let mut out: Vec<String> = now.iter().filter(|p| was(&p.name).is_none_or(|w| !w.same(p))).map(|p| p.name.clone()).collect();
        out.extend(self.before.iter().filter(|p| !now.iter().any(|n| n.name == p.name)).map(|p| p.name.clone()));
        out.sort();
        out
    }

    /// Refuses a step on fixture `name` when an import put another shape in place of the
    /// built-in one: the step reads its sizes, and a change of them would take that shape
    /// away.
    pub(super) fn keeps_its_shape(&self, name: &str) -> Result<(), CommandError> {
        match model::find_by_name(&self.twin, name) {
            Some(e) if vise_print::reshaped(&self.twin, &e) => Err(CommandError::Invalid(vise_print::not_built(name))),
            _ => Ok(()),
        }
    }

    pub(super) fn is_vise(&self, name: &str) -> bool {
        self.before.iter().any(|p| p.name == name && p.def.vise.is_some())
    }

    /// CamCraft placed vise `name` with these steps (`whole`), or moved the steel that it
    /// made for it: write down what stands. Only the steel that was CamCraft's before the
    /// step is, and none becomes so. An imported shape gets no placement (`vise_print`).
    pub(super) fn record(&mut self, name: &str, whole: bool) {
        // The mark of a pair that the step took out is nothing.
        let mine: Vec<Marks> = self.made.iter().filter(|(v, _)| v == name).map(|(_, n)| Marks::of_steel(&self.twin, name, n)).collect();
        mine.into_iter().for_each(|mark| self.run(mark));
        let mark = Marks::of_vise(&self.twin, name, whole);
        self.run(mark);
    }

    /// Two fixtures that share a space after the step and not before it: one that moved,
    /// and why that is wrong.
    pub(super) fn clash(&self) -> Option<(String, String)> {
        let (moved, now) = (self.moved(), placed_in(&self.twin, self.setup.as_deref()));
        for a in now.iter().filter(|p| moved.contains(&p.name)) {
            let body = a.body();
            let solid = Solid::new(&body);
            for b in now.iter().filter(|b| b.name != a.name) {
                let other = b.body();
                if meet(&solid, &Solid::new(&other)) && !self.met(&a.name, &b.name) {
                    let why = format!("'{}' would stand in the space of '{1}': move or delete '{1}' first", a.name, b.name);
                    return Some((a.name.clone(), why));
                }
            }
        }
        None
    }

    /// Did the two share a space before the step?
    fn met(&self, a: &str, b: &str) -> bool {
        let body = |n: &str| self.before.iter().find(|p| p.name == n).map(Placed::body);
        body(a).zip(body(b)).is_some_and(|(a, b)| meet(&Solid::new(&a), &Solid::new(&b)))
    }

    /// Why the setup is not right after the step, with the fixture at fault. `vises`:
    /// the ones that must hold the stock then.
    pub(super) fn wrong(&self, vises: &[String]) -> Option<(String, String)> {
        if let Some(clash) = self.clash() {
            return Some(clash);
        }
        let facts = vise_facts(&self.twin, self.setup.as_deref());
        for name in vises {
            let Some(f) = facts.iter().find(|f| f.vise == *name) else { return Some((name.clone(), format!("'{name}' is not there"))) };
            if let Some(found) = f.held() {
                return Some((name.clone(), format!("'{}': {}", found.fixture, found.what)));
            }
            if f.spare || f.seat.is_none() {
                return Some((name.clone(), format!("'{name}' would not hold the stock")));
            }
        }
        self.taken_in(&facts)
    }

    /// A thing that stood there before the step, and that only the step brings between the
    /// jaws of a vise: that vise, and why it is wrong.
    fn taken_in(&self, now: &[ViseFact]) -> Option<(String, String)> {
        now.iter().find_map(|f| {
            let (_, was) = self.within.iter().find(|(v, _)| *v == f.vise)?;
            let n = f.steel.iter().find(|n| !was.contains(n) && self.before.iter().any(|p| p.name == **n))?;
            Some((f.vise.clone(), format!("'{n}' would then stand between the jaws of '{}': move or delete '{n}' first", f.vise)))
        })
    }

    /// Each of `vises` that stood as CamCraft placed it does so again, with the steel that
    /// CamCraft made for it. Before the setup is judged, so that the check has the very
    /// document that the step leaves, and need not judge it again.
    pub(super) fn settle(&mut self, vises: &[String]) {
        for name in vises.iter().filter(|n| !self.settled(n)).cloned().collect::<Vec<_>>() {
            let whole = self.fitted.contains(&name);
            self.record(&name, whole);
        }
    }

    /// The vises that CamCraft made steel for.
    pub(super) fn with_steel(&self) -> Vec<String> {
        self.made.iter().map(|(v, _)| v.clone()).collect()
    }

    /// Has vise `name` nothing to write down?
    fn settled(&self, name: &str) -> bool {
        let there = |n: &str| model::find_by_name(&self.twin, n).is_some();
        let steel = self.made.iter().filter(|(v, n)| v == name && there(n)).all(|(_, n)| vise_print::owns(&self.twin, name, n));
        steel && (Fit::stands(&self.twin, name) || !self.fitted.iter().any(|f| f == name))
    }

    pub(super) fn into_steps(self) -> Steps {
        self.steps
    }
}

/// The document once `step` ran, which it has not seen.
pub(super) fn after(world: &World, step: &dyn Command) -> World {
    let twin = twin::of_the_holds(world);
    step.apply(&twin);
    twin
}

impl Command for Marks {
    fn apply(&self, world: &World) {
        self.write(world, true);
    }

    fn invert(&self, world: &World) {
        self.write(world, false);
    }
}

#[cfg(test)]
#[path = "vise_hold_tests.rs"]
mod tests;
