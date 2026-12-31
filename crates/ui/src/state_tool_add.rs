//! Adding a tool to the document (#4567, #6537): the status line of an
//! `AddTool` - its number, and each note of the command - and the catalog's
//! add, which holds the tool's speed to the machine's spindle limit.
//! Provenance: our own command dispatch; no HSMWorks material involved.

use camcraft_app::commands::{AddTool, CommandError, HolderPick};
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::tools::Tool;
use camcraft_app::world::World;

use super::{ErrorScope, State};

/// The command that adds a shipped tool: the machine's default holder, and the
/// speed held to the spindle.
fn catalog_add(world: &World, name: &str, tool: Tool) -> Result<AddTool, CommandError> {
    let mut add = AddTool::with_holder(world, name, tool, HolderPick::MachineDefault)?;
    add.clamp_to_spindle(world);
    Ok(add)
}

impl State {
    /// #6537: a catalog tool added from the tool library: like `AddTool`,
    /// then its speed above the machine's spindle limit is held to it.
    pub(super) fn add_catalog_tool(&mut self, name: &str, tool: Tool) {
        self.land_added_tool(name, catalog_add(&self.world, name, tool));
    }

    /// `copy` as "Add to document" lands it now, and a line for each thing that
    /// is not as the library has it. A shipped tool is read from the very command
    /// that adds it, an own one from the plan of its import.
    pub(crate) fn as_it_lands(&self, copy: LibraryTool, mine: bool) -> Result<(LibraryTool, Vec<String>), String> {
        if mine {
            return camcraft_app::my_tools::for_document(&self.world, copy);
        }
        let add = catalog_add(&self.world, &copy.name, copy.tool).map_err(|e| e.to_string())?;
        let notes = add.note().into_iter().chain(add.clamp_note()).chain(add.warning()).collect();
        let body = add.holder_body().cloned();
        Ok((LibraryTool { body, ..LibraryTool::bare(copy.name, add.definition().clone()) }, notes))
    }

    pub(super) fn land_added_tool(
        &mut self,
        name: &str,
        command: Result<AddTool, CommandError>,
    ) -> bool {
        match command {
            Ok(command) => {
                let number = command.number();
                let notes: Vec<String> = command
                    .note()
                    .into_iter()
                    .chain(command.clamp_note())
                    .chain(command.warning())
                    .collect();
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = if notes.is_empty() {
                    format!("tool {name} added (T{number})")
                } else {
                    format!("tool {name} added (T{number}) - {}", notes.join(" - "))
                };
                true
            }
            Err(err) => {
                self.refuse(ErrorScope::Tool, format!("tool not added: {err}"));
                false
            }
        }
    }
}
