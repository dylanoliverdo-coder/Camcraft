//! Prepare the New setup guide's existing editor commands as one undo step.
//! Provenance: our own setup materialization and command history rules (#4568).

use flecs_ecs::prelude::World;

use crate::commands::{
    BatchCommand, Command, CommandError, CreateSetup, History, SetStock, SetWcsOrigin,
};
use crate::geometry::Point3;
use crate::machine::library::{MachineSource, read_for_assign};
use crate::model;
use crate::schema::{Location, MachineDef, PostRef, STOCK_NAME};
use crate::setup;

#[derive(Clone, Debug)]
pub struct SetupGuideBlock {
    /// X, Y and Z dimensions in millimetres.
    pub size: [f64; 3],
    pub location: Location,
}

/// In-memory choices. Dropping the draft leaves the world and history alone.
#[derive(Clone, Debug, Default)]
pub struct SetupGuideDraft {
    /// `None` uses the next available SetupN.
    pub name: Option<String>,
    /// `None` follows the document's machine; a choice mounts it on this setup only.
    pub machine: Option<MachineSource>,
    /// `None` follows the document's post; a choice posts this setup only (#5393).
    pub post: Option<PostRef>,
    /// `None` keeps legacy stock on the first setup and leaves later stock empty.
    pub block: Option<SetupGuideBlock>,
    /// XYZ in millimetres. `None` leaves the origin alone; an edit keeps orientation.
    pub origin: Option<Point3>,
    /// Confirm that explicit edits to the first setup also affect unassigned operations.
    pub confirm_unassigned_operations: bool,
}

impl SetupGuideDraft {
    /// Validate the whole draft without changing the document. Returns the planned setup name.
    pub fn validate(&self, world: &World) -> Result<String, CommandError> {
        self.prepare(world).map(|(name, _)| name)
    }

    /// Revalidate against the live document and execute one undoable setup creation.
    pub fn finish(&self, world: &World, history: &mut History) -> Result<String, CommandError> {
        let (name, batch) = self.prepare(world)?;
        history.execute(world, batch);
        Ok(name)
    }

    fn prepare(&self, world: &World) -> Result<(String, BatchCommand), CommandError> {
        let mut create = CreateSetup::new(world, self.name.as_deref(), None)?;
        let name = create.name().to_owned();
        let stock_name = &create.def.stock;
        let wcs_name = &create.def.wcs;
        let first = stock_name == STOCK_NAME;
        check_furniture(world, &name, stock_name, first, model::is_stock)?;
        check_furniture(world, &name, wcs_name, first, model::is_wcs)?;

        let stock = self
            .block
            .as_ref()
            .map(|block| SetStock::for_planned_block(world, stock_name, block.size, block.location))
            .transpose()?;
        let origin = self
            .origin
            .map(|pos| {
                let label = setup::wcs_label(world, Some(&name));
                SetWcsOrigin::for_planned_origin(world, wcs_name, &label, pos)
            })
            .transpose()?;
        if let Some(source) = &self.machine {
            let (path, machine) = read_for_assign(source).map_err(CommandError::Invalid)?;
            crate::commands::setup_mount::validate_machine(&machine)?;
            create.def.machine = Some(MachineDef {
                path,
                machine: Some(machine),
            });
        }

        if let Some(post) = &self.post {
            let post = crate::posting::aliases::current_ref(post.clone());
            crate::commands::post::validate(&post)?;
            // The post must serve the machine this setup will mount: its own
            // choice, else the document's (the same rule as the picker, #5393).
            if let crate::schema::PostRef::Named(post_name) = &post {
                let machine = match &create.def.machine {
                    Some(def) => def.machine.clone(),
                    None => crate::setup_mount::document_machine(world).1,
                };
                let kind = crate::machine::kind(machine.as_ref());
                if !crate::posting::post_serves(post_name, kind) {
                    return Err(CommandError::Invalid(format!(
                        "post {post_name} does not serve a {} machine",
                        kind.word()
                    )));
                }
            }
            create.def.post = Some(post);
        }

        let needs_confirmation = first
            && !self.confirm_unassigned_operations
            && (self.machine.is_some() || self.post.is_some() || stock.is_some() || origin.is_some());
        for (key, entity) in setup::operation_order(world) {
            let Some(operation) = model::operation_of(world, &entity) else {
                continue;
            };
            if operation.setup.as_deref() == Some(name.as_str()) {
                return Err(CommandError::Needs(format!(
                    "Operation '{key}' already refers to '{name}'. Choose another setup name."
                )));
            }
            if needs_confirmation && operation.setup.is_none() {
                return Err(CommandError::Needs(format!(
                    "Changes to the first setup affect unassigned operations, including '{key}'. Confirm these changes before finishing."
                )));
            }
        }

        let mut commands: Vec<Box<dyn Command>> = vec![Box::new(create)];
        if let Some(stock) = stock {
            commands.push(Box::new(stock));
        }
        if let Some(origin) = origin {
            commands.push(Box::new(origin));
        }
        Ok((name, BatchCommand::new("New setup", commands)))
    }
}

fn check_furniture(
    world: &World,
    setup_name: &str,
    name: &str,
    first: bool,
    is_expected_kind: fn(&World, &flecs_ecs::prelude::Entity) -> bool,
) -> Result<(), CommandError> {
    if setup::is_furniture_of_other(world, name, setup_name)
        || model::find_by_name(world, name).is_some_and(|e| !first || !is_expected_kind(world, &e))
    {
        return Err(CommandError::NameConflict(name.to_owned()));
    }
    Ok(())
}
