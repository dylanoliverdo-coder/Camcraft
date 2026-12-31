//! Insert a fixture library entry into a setup (#339 slice 6) in ONE
//! undo unit: a fresh model carrying the entry's facets, its datum
//! placed on the picked frame, wearing the `FixtureDef` of the setup.
//! The result is an ordinary tagged model - the project file saves and
//! reloads it like any imported fixture, with no new key.
//!
//! Placement: the entry's datum `D` is a frame in the mesh's own frame
//! and the pick `P` a frame in the document's world, so the model's
//! `Location` is `P ∘ D⁻¹` - the datum lands on the pick, axes and all.
//!
//! Provenance: our own composition of the import and tag commands;
//! rigid-frame composition from published quaternion algebra. No vendor
//! fixture material consulted.

use flecs_ecs::prelude::World;

use crate::commands::fixture::check_location;
use crate::commands::turn_places::{LOOSE, Placed, tagged_on, write_note};
use crate::commands::{Command, CommandError};
use crate::fixture::MACHINE_TABLE;
use crate::fixture_clash::place;
use crate::fixture_library::{FixtureEntry, check_entry};
use crate::geometry::{Point3, Triangle, quat_conjugate, quat_mul, quat_rotate_point};
use crate::model;
use crate::schema::{FixtureDef, Location};
use crate::setup;

/// `p ∘ d⁻¹` for unit rotations: the model pose that puts frame `d` of
/// the mesh on frame `p` of the world.
#[must_use]
pub fn place_datum(p: Location, d: Location) -> Location {
    let inv_rot = quat_conjugate(d.rot);
    let back = quat_rotate_point(inv_rot, d.pos);
    let inv_pos = Point3::new(-back.x, -back.y, -back.z);
    let r = quat_rotate_point(p.rot, inv_pos);
    Location { pos: Point3::new(r.x + p.pos.x, r.y + p.pos.y, r.z + p.pos.z), rot: quat_mul(p.rot, inv_rot) }
}

/// The first free model name for `base`: `base`, then `base (2)`, ...
/// (inserting the same vise twice is ordinary shop work).
#[must_use]
pub fn free_name(world: &World, base: &str) -> String {
    let taken = |n: &str| n == MACHINE_TABLE || !model::name_is_free(world, n);
    if !taken(base) {
        return base.to_owned();
    }
    (2u32..)
        .map(|k| format!("{base} ({k})"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| format!("{base} (copy)"))
}

pub struct InsertFixture {
    name: String,
    facets: std::sync::Arc<[Triangle]>,
    step_source: Option<String>,
    location: Location,
    def: FixtureDef,
    asked: Placed,
}

/// The operations that ask for a check because the new fixture `name` of `setup` brings `facets` into a
/// stock that they cut (#10163), as the first import of the same body does. A fixture of
/// another setup is read by no strike check of theirs.
pub(super) fn asked_by_insert(world: &World, (name, setup): (&str, Option<&str>), facets: &[Triangle], at: Location) -> Placed {
    let solid: Vec<Triangle> = facets.iter().map(|t| place(*t, at)).collect();
    tagged_on(world, name, &solid, setup).0
}

impl InsertFixture {
    /// Insert `entry` as a fixture of setup context `setup_name` (`None`
    /// = the implicit first setup) with its datum at `pick`. Refused when
    /// the setup is gone, the pick is not a finite rigid frame, or the
    /// entry would not read back from a library.
    pub fn new(
        world: &World,
        entry: &FixtureEntry,
        setup_name: Option<&str>,
        pick: Location,
    ) -> Result<Self, CommandError> {
        check_entry(entry).map_err(CommandError::Invalid)?;
        if let Some(s) = setup_name
            && !setup::exists(world, s)
        {
            return Err(CommandError::NotFound(s.to_string()));
        }
        let pick = check_location(pick, "fixture datum")?;
        let datum = check_location(entry.datum, "library datum")?;
        let location = check_location(place_datum(pick, datum), "fixture")?;
        let facets: std::sync::Arc<[Triangle]> = if entry.step_source.is_none()
            && let Some(prof) = &entry.profile
        {
            prof.mesh().map_err(CommandError::Invalid)?.facets
        } else {
            entry.facets.clone().into()
        };
        let name = free_name(world, &entry.name);
        Ok(InsertFixture {
            asked: asked_by_insert(world, (&name, setup_name), &facets, location),
            name,
            facets,
            step_source: entry.step_source.clone(),
            location,
            def: FixtureDef {
                setup: setup_name.map(str::to_owned),
                fixed: false,
                profile: entry.profile.clone(),
                ..FixtureDef::default()
            },
        })
    }

    /// The model name the insert lands as.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The model pose the insert writes.
    #[must_use]
    pub fn location(&self) -> Location {
        self.location
    }

    /// Mark the insert as built-in vise `vise` (#788): the marker carries
    /// the parameters its facets were generated from. A vise of CamCraft is no
    /// part of a stock, so it asks nothing, as its move does.
    #[must_use]
    pub fn with_vise(mut self, vise: crate::vise::ViseParams) -> Self {
        self.asked.clear();
        self.def.vise = Some(vise);
        self
    }

    /// CamCraft put it on the stock, as `fit` says: it goes with a changed stock
    /// (`vise_follow`).
    #[must_use]
    pub(crate) fn with_fit(mut self, fit: Option<crate::vise_print::Fit>) -> Self {
        self.def.fitted = fit;
        self
    }

    /// Mark the insert as fixture plate `plate` (#819): the marker carries
    /// its hole grid (and a built-in plate's parameters). It asks nothing, as
    /// [`Self::with_vise`].
    #[must_use]
    pub fn with_plate(mut self, plate: crate::plate::PlateDef) -> Self {
        self.asked.clear();
        self.def.plate.plate = Some(plate);
        self
    }

    /// Mark the insert as mod-vise jaw block `jaw` (#820).
    #[must_use]
    pub fn with_mod_jaw(mut self, jaw: crate::modvise::JawParams) -> Self {
        self.def.mod_jaw = Some(jaw);
        self
    }

    /// Record the insert's place on a plate (#820: a jaw block lands
    /// seated on its hole, a rider of the plate from the start).
    #[must_use]
    pub fn with_mount(mut self, mount: crate::plate::PlateMount) -> Self {
        self.def.plate.mount = Some(mount);
        self
    }

    /// Mark the insert as built-in accessory `accessory` (#789). A rotary
    /// subplate (#821) stands still under the rotary: it lands fixed.
    #[must_use]
    pub fn with_accessory(mut self, accessory: crate::accessory::Accessory) -> Self {
        self.def.fixed |= matches!(accessory, crate::accessory::Accessory::RotarySubplate { .. });
        self.def.accessory = Some(accessory);
        self
    }

    /// The operations that ask read `steel` in place of the drawn facets.
    #[must_use]
    pub(super) fn asked_with(mut self, world: &World, steel: &[Triangle]) -> Self {
        self.asked = asked_by_insert(world, (&self.name, self.def.setup.as_deref()), steel, self.location);
        self
    }

    /// The marker the insert writes.
    #[must_use]
    pub fn def(&self) -> &FixtureDef {
        &self.def
    }
}

impl Command for InsertFixture {
    fn apply(&self, world: &World) {
        if model::find_by_name(world, &self.name).is_some() {
            // Redo replay over a re-found entity: the ImportModel convention.
            return;
        }
        let entity = model::spawn(world, &self.name);
        model::set_facets(world, &entity, self.facets.clone());
        model::set_rev(world, &entity, 1);
        model::set_transform(world, &entity, self.location);
        crate::step_source::set(world, &entity, self.step_source.as_deref());
        entity.entity_view(world).set(self.def.clone());
        write_note(world, &self.asked, LOOSE, true);
    }

    fn invert(&self, world: &World) {
        write_note(world, &self.asked, LOOSE, false);
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
    }
}
