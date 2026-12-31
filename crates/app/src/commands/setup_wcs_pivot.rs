//! `SetSetupWcsFromPivot` (#5455): state where the setup's WCS origin is
//! from the point its work-turning rotary pivots about (mm, along the
//! document axes), change it, or clear it (`None`: not stated - the swing
//! clauses read the WCS origin as the pivot, and the post says so).
//! Construction validates the figure (finite, within `MAX_COORD_MM`) and
//! refuses a no-op; `apply` / `invert` are pure writes of
//! `SetupDef::wcs_from_pivot`, one History step.
//!
//! Provenance: our own design (the `SetSetupNoseToAxis` shape, #821); no
//! vendor implementation inspected.

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::posting::swing_pivot;
use crate::schema::SetupDef;

/// Write a setup's stated `wcs_from_pivot`; `None` clears it.
#[derive(Debug)]
pub struct SetSetupWcsFromPivot {
    setup: String,
    prev: Option<[f64; 3]>,
    next: Option<[f64; 3]>,
}

impl SetSetupWcsFromPivot {
    /// Refused: an unknown setup, a figure that is not three finite
    /// coordinates within `MAX_COORD_MM`, or no change.
    pub fn new(world: &World, setup: &str, next: Option<[f64; 3]>) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, setup).ok_or_else(|| CommandError::NotFound(setup.to_string()))?;
        let prev = entity
            .entity_view(world)
            .try_get::<&SetupDef>(|d| d.wcs_from_pivot)
            .ok_or_else(|| CommandError::Invalid(format!("'{setup}' is not a setup")))?;
        if let Some(why) = swing_pivot::invalid(next) {
            return Err(CommandError::Invalid(format!("setup '{setup}': {why}")));
        }
        if prev == next {
            return Err(CommandError::Invalid(match next {
                None => format!("setup '{setup}' states no WCS origin from its rotary pivot"),
                Some(_) => format!("setup '{setup}' already states that WCS origin from its rotary pivot"),
            }));
        }
        Ok(Self { setup: setup.to_owned(), prev, next })
    }
}

/// Pure write of one setup's `wcs_from_pivot`; a missing setup is a no-op
/// (idempotent undo). `SetWcsOrigin` uses it to keep the pivot in place.
pub(super) fn write(world: &World, setup: &str, value: Option<[f64; 3]>) {
    let Some(entity) = model::find_by_name(world, setup) else {
        return;
    };
    let view = entity.entity_view(world);
    if let Some(mut def) = view.try_get::<&SetupDef>(|d| d.clone()) {
        def.wcs_from_pivot = value;
        view.set(def);
    }
}

impl Command for SetSetupWcsFromPivot {
    fn apply(&self, world: &World) {
        write(world, &self.setup, self.next);
    }

    fn invert(&self, world: &World) {
        write(world, &self.setup, self.prev);
    }
}
