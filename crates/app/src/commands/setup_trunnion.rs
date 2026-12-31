//! `SetSetupTrunnion` (#3592): state where the setup's AC trunnion `A`
//! pivot stands (machine mm) and the point its work offset is set on,
//! change them, or clear them (`None`: the machine file's pivot, the
//! datum on the `C` platter centre). Construction validates the figures
//! (finite, within `MAX_COORD_MM`) and refuses a no-op; `apply` /
//! `invert` are pure writes of `SetupDef::trunnion_pivot` and
//! `SetupDef::work_datum`, one History step for the pair.
//!
//! Provenance: our own design (the `SetSetupNoseToAxis` shape, #821); no
//! vendor implementation inspected.

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::SetupDef;
use crate::setup_trunnion::{self, WorkDatum};

/// A setup's stated pivot and work datum.
type Stated = (Option<[f64; 3]>, Option<WorkDatum>);

/// Write a setup's stated trunnion pivot and work datum; `None` clears.
#[derive(Debug)]
pub struct SetSetupTrunnion {
    setup: String,
    prev: Stated,
    next: Stated,
}

impl SetSetupTrunnion {
    /// Refused: an unknown setup, a pivot or datum that is not three
    /// finite coordinates within `MAX_COORD_MM`, or no change.
    pub fn new(
        world: &World,
        setup: &str,
        pivot: Option<[f64; 3]>,
        datum: Option<WorkDatum>,
    ) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, setup).ok_or_else(|| CommandError::NotFound(setup.to_string()))?;
        let prev = entity
            .entity_view(world)
            .try_get::<&SetupDef>(|d| (d.trunnion_pivot, d.work_datum))
            .ok_or_else(|| CommandError::Invalid(format!("'{setup}' is not a setup")))?;
        if let Some(why) = setup_trunnion::invalid(pivot, datum) {
            return Err(CommandError::Invalid(format!("setup '{setup}': {why}")));
        }
        let next = (pivot, datum);
        if prev == next {
            return Err(CommandError::Invalid(format!(
                "setup '{setup}' already states that trunnion pivot and work datum"
            )));
        }
        Ok(Self { setup: setup.to_owned(), prev, next })
    }
}

fn write(world: &World, setup: &str, value: Stated) {
    let Some(entity) = model::find_by_name(world, setup) else {
        return;
    };
    let view = entity.entity_view(world);
    if let Some(mut def) = view.try_get::<&SetupDef>(|d| d.clone()) {
        def.trunnion_pivot = value.0;
        def.work_datum = value.1;
        view.set(def);
    }
}

impl Command for SetSetupTrunnion {
    fn apply(&self, world: &World) {
        write(world, &self.setup, self.next);
    }

    fn invert(&self, world: &World) {
        write(world, &self.setup, self.prev);
    }
}
