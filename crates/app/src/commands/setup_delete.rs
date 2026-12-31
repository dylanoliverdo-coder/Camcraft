//! Setup deletion and its guards, split from commands::setup (#398).
//! Provenance: our own design over general re-clamp practice; no vendor implementation inspected.
//!
//! The setup after the deleted one can take another block then
//! (`setup_stock::previous`). Where that block turns, or is another one, under a
//! fixture that an operation can cut, that operation asks for a check (#8877).

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::DeleteEntity;
use super::turn_places::Changes;
use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::{STOCK_NAME, SetupDef, LEGACY_WCS_NAMES};
use crate::setup;

/// Delete a setup, its private furniture, and its claim on the program.
/// Refused while any operation still machines in it.
pub struct DeleteSetup {
    name: String,
    def: SetupDef,
    /// Furniture that goes with the setup: entities this setup alone
    /// names. Shared legacy names (`Stock`, `G54`..) and anything
    /// another setup points at are NOT deleted.
    stock: Option<Box<DeleteEntity>>,
    /// The owned WCS: its name, placement, (#1720) flipped axes and
    /// (#8281) stock anchor (`DeleteEntity` keeps them all).
    wcs: Option<Box<DeleteEntity>>,
    prev_active: Option<String>,
    /// #8281: the origin of the setup after it, when that one takes a
    /// carried stock from now on.
    follow: super::wcs_follow_stock::WcsFollow,
    /// The operations of the setups that stay and that ask for a check.
    places: Changes,
}

impl DeleteSetup {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, name)
            .ok_or_else(|| CommandError::NotFound(name.to_string()))?;
        let def = entity
            .entity_view(world)
            .try_get::<&SetupDef>(|d| d.clone())
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a setup")))?;
        // Refusal: an operation that would orphan its own program
        // position. `belongs` is the single predicate the order law uses.
        // #155: a Pause / Home entry of its list holds it the same way.
        for (op_name, op_e) in crate::program_entry::sequence(world) {
            let declared = crate::program_entry::declared_setup(world, &op_e);
            if setup::belongs(world, declared.as_deref(), name) {
                return Err(CommandError::Invalid(format!(
                    "'{op_name}' machines in '{name}' - move or delete it first"
                )));
            }
        }
        // #316: a setup placed relative to this one would lose the setup
        // its edits follow - refused by name, like an operation.
        // #1862: a DXF profile lies on this setup's stock - it is not
        // deleted with the setup behind the user's back.
        if let Some(profile) = crate::sketch::placed_in(world, Some(name)).first() {
            return Err(CommandError::Invalid(format!(
                "the DXF profile '{profile}' is placed in '{name}' - delete it first"
            )));
        }
        if let Some(child) = crate::setup_relative::dependents(world, name).first() {
            return Err(CommandError::Invalid(format!(
                "'{child}' is placed relative to '{name}' - unlink it first"
            )));
        }
        let owned = |n: &str| {
            n != STOCK_NAME
                && !LEGACY_WCS_NAMES.contains(&n)
                && !setup::is_furniture_of_other(world, n, name)
        };
        // Reuse the full entity snapshots. A second stock snapshot missed
        // the datum-copy marker, raw stock marks and exact geometry revision.
        let stock = if owned(&def.stock) && model::find_by_name(world, &def.stock).is_some_and(|e| model::is_stock(world, &e)) {
            Some(Box::new(DeleteEntity::new(world, &def.stock)?))
        } else {
            None
        };
        let wcs = if owned(&def.wcs) && model::find_by_name(world, &def.wcs).is_some_and(|e| model::is_wcs(world, &e)) {
            Some(Box::new(DeleteEntity::new(world, &def.wcs)?))
        } else {
            None
        };
        let rehold = crate::setup_rehold::Rehold { removed: Some(name), ..Default::default() };
        Ok(DeleteSetup {
            follow: super::wcs_follow_stock::WcsFollow::after(world, &rehold)?,
            name: name.to_string(),
            def,
            stock,
            wcs,
            prev_active: setup::active(world),
            places: Changes::without(world, name)?,
        })
    }
}

/// What a document would lose with its only setup `name`. A document without a
/// named setup has one all the same: the shared stock, the shared work zero
/// and the document's machine and post. Empty when the setup is just that, so
/// it can go and the document posts as before, but for the setup's name.
#[must_use]
pub fn only_setup_holds(world: &World, name: &str) -> Vec<&'static str> {
    let Some(def) = setup::def_of(world, name) else { return Vec::new() };
    let shared = SetupDef {
        stock: STOCK_NAME.to_owned(),
        wcs: LEGACY_WCS_NAMES[0].to_owned(),
        datum_from: String::new(),
        work_offset: setup::document_work_offset(world),
        part_alignment: None,
        machine: None,
        post: None,
        post_source: Default::default(),
        relative_to: None,
        stock_source: None,
        post_options: None,
        post_properties: None,
        nose_to_axis: None,
        workholding_max_rpm: None,
        sheet_job: None,
        part_in_spindle: None,
        trunnion_pivot: None,
        work_datum: None,
        wcs_from_pivot: None,
        order: def.order,
    };
    let parts = [
        ("its machine", def.machine != shared.machine),
        ("its post", def.post != shared.post || def.post_source != shared.post_source || def.post_options != shared.post_options || def.post_properties != shared.post_properties),
        ("its stock", def.stock != shared.stock),
        ("its work zero", def.wcs != shared.wcs || def.work_offset != shared.work_offset),
    ];
    let mut out: Vec<&'static str> = parts.into_iter().filter(|(_, own)| *own).map(|(what, _)| what).collect();
    if out.is_empty() && def != (SetupDef { datum_from: def.datum_from.clone(), ..shared }) {
        out.push("its settings");
    }
    out
}

impl Command for DeleteSetup {
    fn apply(&self, world: &World) {
        for furniture in [&self.stock, &self.wcs].into_iter().flatten() {
            furniture.apply(world);
        }
        if let Some(e) = model::find_by_name(world, &self.name) {
            model::remove(world, &e);
        }
        self.follow.apply(world);
        self.places.write(world, true);
        // The active-setup singleton is left pointing where it pointed:
        // `setup::active`'s existence fallback makes a deleted name read
        // as the first remaining setup, exactly the law.
    }

    fn invert(&self, world: &World) {
        self.follow.invert(world);
        self.places.write(world, false);
        let entity = model::spawn(world, &self.name);
        entity.entity_view(world).set(self.def.clone());
        for furniture in [&self.wcs, &self.stock].into_iter().flatten() {
            furniture.invert(world);
        }
        setup::set_active(world, self.prev_active.clone());
    }
}
