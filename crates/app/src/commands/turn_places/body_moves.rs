//! The poses that a fixture command writes (#8605). Only [`BodyMoves`] writes
//! such a pose, and it cannot exist without the carry, so a new fixture command
//! cannot forget it. Nor can it forget the marks of CamCraft (`vise_print`): what a user
//! places, also where it stands already, or what a plate carries, is the user's. Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::Changes;
use crate::commands::CommandError;
use crate::model;
use crate::plate::RiderMove;
use crate::vise_print::Marks;

/// The bodies that a fixture command moves, with what goes with them.
pub(crate) struct BodyMoves {
    moves: Vec<RiderMove>,
    places: Vec<Changes>,
    /// The marks that end by it.
    ended: Marks,
}

impl BodyMoves {
    /// Refused by name when a stored place cannot go with its body.
    pub(crate) fn new(world: &World, moves: Vec<RiderMove>) -> Result<Self, CommandError> {
        // A fixture moves no stock, so no DXF profile rides here.
        let mut places = moves.iter().map(|m| Changes::model(world, &m.name, m.before, m.after, |_| None, &[])).collect::<Result<Vec<_>, _>>()?;
        super::join(&mut places)?;
        let ended = moves.iter().fold(Marks::default(), |all, m| all.and(Marks::ended_by(world, &m.name)));
        Ok(Self { moves, places, ended })
    }

    /// A command that moves no body.
    pub(crate) fn none() -> Self {
        Self { moves: Vec::new(), places: Vec::new(), ended: Marks::default() }
    }

    pub(crate) fn list(&self) -> &[RiderMove] {
        &self.moves
    }

    /// Write the poses and the places: after the move, or before it on undo.
    pub(crate) fn write(&self, world: &World, forward: bool) {
        for places in &self.places {
            places.write(world, forward);
        }
        for m in &self.moves {
            if let Some(e) = model::find_by_name(world, &m.name) {
                model::set_transform(world, &e, if forward { m.after } else { m.before });
            }
        }
        self.ended.write(world, forward);
    }
}
