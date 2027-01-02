//! #9469: the warning for the spot drills that a tool table gave no clear
//! point angle. They land with a guess of 120 degrees, which sets the depth
//! of a spot, so one row of the Issues card names them. The row stands until
//! the angle of each tool is set or the user dismisses it; the status line
//! of the import goes after some seconds. A tool that is deleted, or whose
//! import is undone, is not named, and a redo or an undo names it again.
//! View state: not in the project file.
//! Provenance: our own code; no HSMWorks material involved.

use std::cell::RefCell;

use camcraft_app::schema::{Name, ToolDef};
use camcraft_app::tools::ToolKind;
use camcraft_app::{model, world::World};
use flecs_ecs::prelude::IdOperations;

use crate::state::State;

/// One tool, and the guess that it landed with.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Guess {
    entity: u64,
    name: String,
    /// The name that it landed with: a redo of the import makes that one.
    landed: String,
    /// The bits of the guessed angle: another value is the user's.
    angle: u64,
    /// The tool is in the document and still has the guess.
    stands: bool,
}

/// The guesses of the document, and the words of their row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GuessedAngles {
    guesses: RefCell<Vec<Guess>>,
    words: RefCell<Option<String>>,
    /// How many frames built the words again.
    #[cfg(test)]
    pub(crate) builds: std::cell::Cell<usize>,
}

impl GuessedAngles {
    fn add(&mut self, world: &World, names: &[String]) {
        let guesses = self.guesses.get_mut();
        for name in names {
            let Some(entity) = model::find_by_name(world, name) else { continue };
            let Some(tool) = model::tool_of(world, &entity) else { continue };
            guesses.retain(|g| g.name != *name);
            guesses.push(Guess { entity: u64::from(entity), name: name.clone(), landed: name.clone(), angle: tool.tip_angle.to_bits(), stands: true });
        }
        *self.words.get_mut() = words(guesses);
    }

    /// The row's words, `None` when no guess stands. The words are built
    /// again only when a tool of the list changed.
    pub(crate) fn warning(&self, world: &World) -> Option<String> {
        let mut guesses = self.guesses.borrow_mut();
        if guesses.is_empty() {
            return None;
        }
        let mut changed = false;
        for g in guesses.iter_mut() {
            // A redo makes the tool again as another entity: then by name.
            let (mut own, mut by_name, mut by_landed) = (None, false, false);
            world.each_entity::<(&Name, &ToolDef)>(|e, (name, def)| {
                let stands = def.tool.kind == ToolKind::SpotDrill && def.tool.tip_angle.to_bits() == g.angle;
                if *e.id() == g.entity {
                    own = Some(stands);
                    if name.0 != g.name {
                        g.name.clone_from(&name.0);
                        changed = true;
                    }
                } else if name.0 == g.name {
                    by_name = stands;
                } else if name.0 == g.landed {
                    by_landed = stands;
                }
            });
            if own.is_none() && by_landed && !by_name {
                g.name.clone_from(&g.landed);
                changed = true;
            }
            let stands = own.unwrap_or(by_name || by_landed);
            changed |= stands != g.stands;
            g.stands = stands;
        }
        if changed {
            let _span = crate::frame_cost::span("issues_guessed_angles");
            #[cfg(test)]
            self.builds.set(self.builds.get() + 1);
            *self.words.borrow_mut() = words(&guesses);
        }
        self.words.borrow().clone()
    }
}

fn words(guesses: &[Guess]) -> Option<String> {
    let standing: Vec<&Guess> = guesses.iter().filter(|g| g.stands).collect();
    let angle = f64::from_bits(standing.first()?.angle);
    let names = standing.iter().map(|g| format!("'{}'", g.name)).collect::<Vec<_>>().join(", ");
    let (count, which) = match standing.len() {
        1 => ("1 spot drill has".to_owned(), "the tool"),
        n => (format!("{n} spot drills have"), "each tool"),
    };
    Some(format!(
        "Warning: {count} a point angle of {angle} degrees that is a guess: {names}. \
         It sets the depth of a spot: set the point angle of {which}. Dismiss this row if {angle} degrees is right."
    ))
}

impl State {
    /// The import gave `names` a guessed point angle: a row of the Issues
    /// card, and the first words of the status line, which is cut at its end.
    pub(crate) fn warn_guessed_angles(&mut self, names: &[String]) {
        if names.is_empty() {
            return;
        }
        self.issues_view.reasons.guessed_angles.add(&self.world, names);
        let drills = if names.len() == 1 { "1 spot drill has" } else { &format!("{} spot drills have", names.len()) };
        let line = format!("WARNING: {drills} a guessed point angle - see Issues; {}", *self.status);
        *self.status = line;
    }
}
