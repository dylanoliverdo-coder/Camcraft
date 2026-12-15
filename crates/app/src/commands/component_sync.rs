//! #3645: pull a user library copy of a tool component into the
//! document - the explicit, undoable sync. The library copy updates the
//! document row and keeps the document's id and any omitted cutter facts
//! or running data. The row records the link
//! (`LibraryRef`: the library id and the copy's content hash), and every
//! tool built from the row is derived again, all in one undo step
//! through the edit law of `EditDocumentComponent`. Operations go Stale
//! by their stamps. Our own command model.

use flecs_ecs::prelude::World;

use camcraft_tools::component::ToolComponent;

use crate::commands::tool_assembly::EditDocumentComponent;
use crate::commands::{Command, CommandError};
use crate::component_library::LibraryComponent;
use crate::schema::{DocumentComponent, LibraryRef};
use crate::tool_assembly as ta;

/// Update the document component `id` from its library copy.
pub struct SyncDocumentComponent(EditDocumentComponent);

impl SyncDocumentComponent {
    /// The library copy is the one the row links to, or (no link yet)
    /// the one with the row's id. Refused by name: an id the document
    /// does not hold, a copy the library does not hold, a row that is
    /// already the linked copy, and each refusal of the edit law (a tool
    /// that the new copy cannot build).
    pub fn new(world: &World, id: &str, library: &[LibraryComponent]) -> Result<Self, CommandError> {
        let id = id.trim();
        let Some(row) = ta::component(world, id) else {
            return Err(CommandError::Invalid(format!("the document holds no tool component '{id}'")));
        };
        let lib_id = row.library_ref.as_ref().map_or(id, |r| r.id.as_str());
        let Some(entry) = library.iter().find(|e| e.component.id() == lib_id) else {
            return Err(CommandError::Invalid(format!(
                "the component library holds no tool component '{lib_id}' to sync '{id}' from"
            )));
        };
        let content_hash = entry.content_hash();
        let component = ToolComponent::new(id, entry.component.name(), entry.component.kind().clone())
            .map_err(|e| CommandError::Invalid(e.to_string()))?;
        let next = DocumentComponent {
            component,
            geometry: entry.geometry.clone(),
            library_ref: Some(LibraryRef { id: lib_id.to_owned(), content_hash }),
            milling: entry.milling.or(row.milling),
            running: entry.running.as_ref().or(row.running.as_ref()).cloned(),
            // #3643: the lathe body belongs to the document.
            lathe_body: row.lathe_body.clone(),
            // #3643: the mesh record holds only while the body it names
            // is the row's body.
            mesh: crate::commands::component_mesh::kept(&row, &entry.geometry, row.lathe_body.as_ref()),
        };
        if next == row {
            return Err(CommandError::Invalid(format!("the tool component '{id}' is already up to date with the library")));
        }
        EditDocumentComponent::with_row(world, next).map(Self)
    }

    /// The tools whose records this sync changes (sorted).
    #[must_use]
    pub fn updated_tools(&self) -> Vec<String> {
        self.0.updated_tools()
    }
}

impl Command for SyncDocumentComponent {
    fn apply(&self, world: &World) {
        self.0.apply(world);
    }

    fn invert(&self, world: &World) {
        self.0.invert(world);
    }
}
