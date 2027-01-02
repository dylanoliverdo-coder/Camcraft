//! Seat a fixture at the machined stock again (#8305): the vise and the
//! parallels in it, a chuck, or a plate with its mod vise, in ONE undo unit.
//! The user runs it on a finding of `seat_check`; nothing else moves a
//! placed fixture. The other answer to a finding is [`ConfirmHang`]: the part
//! hangs in the jaws at the height that the document shows.
//!
//! Provenance: our own composition of the vise, accessory and move commands
//! over `seat_check`'s steps.

use flecs_ecs::prelude::World;

use super::rehearsal::Rehearsal;
use crate::commands::{BatchCommand, Command, CommandError, MoveFixture, RefitModVise, SetAccessory, SetVise};
use crate::schema::FixtureDef;
use crate::seat_check::{self, Finding, Level, Step};
use crate::vise_grip::settled;

/// Seat a fixture again.
pub struct SeatFixture {
    batch: BatchCommand,
    finding: Finding,
    moved: Vec<String>,
}

/// The finding that holds fixture `name`, or why there is none.
fn found(world: &World, name: &str) -> Result<Finding, CommandError> {
    if let Some(f) = seat_check::findings(world).into_iter().find(|f| f.fixture == name && f.level == Level::Hold) {
        return Ok(f);
    }
    let e = crate::model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
    let def = crate::fixture::def_of(world, &e).ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a fixture")))?;
    Err(CommandError::Invalid(match crate::held_stock::held(world, def.setup.as_deref()) {
        Err(why) => format!("'{name}': {why}"),
        Ok(None) if crate::model::stock_world_aabb_for(world, def.setup.as_deref()).is_none() => {
            format!("'{name}' is in a setup with no stock: set the stock first (Stock page)")
        }
        // Not judged is not seated (#8378). A small grip is a seat that is known (#9489).
        Ok(_) => match seat_check::findings(world).into_iter().find(|f| f.fixture == name && f.level == Level::Unchecked && f.kind != seat_check::grip::GRIP_SMALL) {
            Some(f) => format!("the seat of '{name}' is not known, so there is nothing to seat: {}", f.what),
            None if !seat_check::has_seat(&def) => format!("the document does not know the seat of '{name}', so there is nothing to seat"),
            None => format!("'{name}' stands at its stock already"),
        },
    }))
}

impl SeatFixture {
    /// Refused by name: `name` stands at the stock already (or its stock is
    /// not known), it cannot hold the stock as it is, a vise would come into another
    /// fixture, or a step is refused.
    /// Planning leaves the document as it was.
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let finding = found(world, name)?;
        if !finding.seats() {
            let why = finding.refusal.clone().unwrap_or_else(|| finding.what.clone());
            return Err(CommandError::Invalid(format!("'{name}' cannot be seated again as it is: {why}")));
        }
        let setup = Some(finding.setup.as_str()).filter(|s| !s.is_empty());
        // Tried out on a twin: a refit reads the plate where it then stands, and a vise
        // does not come into another fixture.
        let mut r = Rehearsal::of(world, setup);
        for step in &finding.steps {
            run(&mut r, step)?;
        }
        // Other steel keeps the rule of the check: a plate can go up beside a block.
        if r.is_vise(name)
            && let Some((_, why)) = r.clash()
        {
            return Err(CommandError::Invalid(format!("'{name}' cannot be seated again as it is: {why}")));
        }
        // CamCraft puts it there: what stands then is on its record.
        r.record(name, true);
        r.settle(&r.with_steel());
        let moved = r.moved();
        Ok(Self { batch: BatchCommand::new(format!("seat {name} on the stock"), r.into_steps()), finding, moved })
    }

    /// Each fixture that the step moves or changes.
    #[must_use]
    pub fn moved(&self) -> &[String] {
        &self.moved
    }

    /// What was found, and what the command changes.
    #[must_use]
    pub fn finding(&self) -> &Finding {
        &self.finding
    }
}

fn run(r: &mut Rehearsal, step: &Step) -> Result<(), CommandError> {
    match step {
        Step::Vise(n, p) => {
            r.keeps_its_shape(n)?;
            r.run(SetVise::new(r.world(), n, (**p).clone())?);
        }
        Step::Accessory(n, a) => {
            r.keeps_its_shape(n)?;
            r.run(SetAccessory::new(r.world(), n, a.clone())?);
        }
        Step::Move(n, at) => {
            r.keeps_its_shape(n)?;
            // What stands there already is not moved: it keeps its mount on a plate.
            let was = crate::model::find_by_name(r.world(), n).and_then(|e| crate::model::transform_of(r.world(), &e));
            if was.is_none_or(|was| settled(*at, was) != was) {
                r.run(MoveFixture::locating(r.world(), n, *at)?);
            }
        }
        Step::Refit(n) => r.run(RefitModVise::to_partner(r.world(), n)?),
    }
    Ok(())
}

impl Command for SeatFixture {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

/// The user's word that the part hangs in the jaws of a fixture with a gap
/// under it, as the document shows it: one undo step. It stands for the
/// numbers of now only (`seat_check::Hang`). For a seat that the document cannot
/// judge it is the word that the user looked at the machine.
pub struct ConfirmHang {
    name: String,
    unseen: bool,
    prev: FixtureDef,
    next: FixtureDef,
}

impl ConfirmHang {
    /// Refused by name: there is no gap under the part, or a jaw does not
    /// touch it (then no height makes the model right).
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        // A hold first, then what is only said.
        let mut all = seat_check::findings(world);
        all.retain(|f| f.fixture == name && f.hang.is_some());
        all.sort_by_key(|f| f.level != Level::Hold);
        let finding = all.into_iter().next().map_or_else(|| found(world, name), Ok)?;
        let unseen = finding.held_unseen();
        let Some(hang) = finding.hang else {
            return Err(CommandError::Invalid(format!("'{name}': the word covers only a gap under the part: {}", finding.what)));
        };
        let e = crate::model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let prev = crate::fixture::def_of(world, &e).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        Ok(Self { name: name.to_owned(), unseen, next: FixtureDef { hangs: Some(hang), ..prev.clone() }, prev })
    }

    /// The word is that something which is not in the model holds the part.
    #[must_use]
    pub fn held_unseen(&self) -> bool {
        self.unseen
    }

    fn write(&self, world: &World, def: &FixtureDef) {
        if let Some(e) = crate::model::find_by_name(world, &self.name) {
            e.entity_view(world).set(def.clone());
        }
    }
}

impl Command for ConfirmHang {
    fn apply(&self, world: &World) {
        self.write(world, &self.next);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.prev);
    }
}
