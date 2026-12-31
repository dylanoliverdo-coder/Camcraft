//! The edits of the open tool editor at the doors of the document: a command
//! that reads the document (Save, Post, an export, a generation) or leaves it
//! (New, Open, another tab, Close, Quit) gets them first, as Apply would land
//! them. A refused edit keeps the editor open with its reason, and the command
//! does not run. A number that is still typed in its field ends its field
//! first: the command waits for the next frame.
//! Provenance: our own rule over our own command queue; no HSMWorks material
//! involved.

use crate::egui_app::tool_library_dialog::leave;
use crate::state::{CommandKind, DocumentId, State};

/// What does not happen while an edit is refused, and whether the command
/// leaves the document. `None`: the command does not read the edits.
fn needs_the_edits(action: &CommandKind, here: DocumentId) -> Option<(&'static str, bool)> {
    use CommandKind as C;
    Some(match action {
        C::SaveProjectDialog | C::SaveProjectAsDialog | C::SaveProjectFile(_) | C::ResolveUnsaved(crate::unsaved::UnsavedChoice::Save) => ("not saved", false),
        C::PostProgramDialog | C::PostProgramFile(_) | C::PostProgramFolder(_) => ("not posted", false),
        C::ApplyPostDialog { post_path, per_op_dir, .. } if post_path.is_some() || per_op_dir.is_some() => ("not posted", false),
        C::ExportAgieInspection(_) | C::SetupSheetDialog | C::SetupSheetFile(_) | C::ToolListExportDialog(_) | C::ToolListExportFile { .. } | C::SheetReportExport { .. } => ("not exported", false),
        C::ExportStockDialog | C::ExportStockFile(_) => ("not exported", false),
        C::GenerateOperation(_) | C::GenerateOperationDraft(_) => ("not generated", false),
        C::RegenerateAll | C::RegenerateSetup(_) | C::RegenerateProgram => ("not regenerated", false),
        C::NewDocument | C::OpenProjectDialog | C::OpenProjectFile(_) | C::OpenProjectReadOnly(_) | C::OpenPicked(_) | C::OpenRecent(..) | C::ActivateDocument(_) => {
            ("the document stays open", false)
        }
        C::CloseDocument(id) => ("the document stays open", *id == here),
        C::Quit => ("the document stays open", true),
        _ => return None,
    })
}

impl State {
    /// The command that can run now: `action`, or nothing while it waits for a
    /// field, or when an edit is refused.
    pub(crate) fn tool_edits_first(&mut self, action: CommandKind) -> Option<CommandKind> {
        let Some((what, leaves)) = needs_the_edits(&action, self.document_id()) else { return Some(action) };
        if self.tool_library.is_some() && std::mem::take(&mut self.tool_list.typing) {
            self.tool_list.waiting.push(action);
            return None;
        }
        leave::land_first(self, what, leaves).then_some(action)
    }
}
