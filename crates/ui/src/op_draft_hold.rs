//! Which commands need the edits of the open page, and the one door that holds a door of
//! the window for a number that is still typed.
//! Provenance: our own page law; no vendor material.

use crate::state::{CommandKind, State};

/// What the page's edits stand in the way of, for a command that reads the
/// document or leaves it: the words of the refusal. `None` for a command that
/// may run beside an open draft.
///
/// A command that writes the operation of the page itself is not here: the
/// draft takes its change in (`mirror_operation`).
pub(crate) fn needs_the_page(action: &CommandKind, page: &str) -> Option<&'static str> {
    use CommandKind as C;
    Some(match action.act() {
        C::SaveProjectDialog | C::SaveProjectAsDialog | C::SaveProjectFile(_) | C::ResolveUnsaved(crate::unsaved::UnsavedChoice::Save) => "not saved",
        C::PostProgramDialog | C::PostProgramFile(_) | C::PostProgramFolder(_) => "not posted",
        C::ApplyPostDialog { post_path, per_op_dir, .. } if post_path.is_some() || per_op_dir.is_some() => "not posted",
        C::ExportAgieInspection(_) | C::SetupSheetDialog | C::SetupSheetFile(_) | C::ToolListExportDialog(_) | C::ToolListExportFile { .. } | C::SheetReportExport { .. } => "not exported",
        C::ExportStockDialog | C::ExportStockFile(_) => "not exported",
        C::GenerateOperation(name) | C::GenerateOperationDraft(name) if name == page => "not generated",
        C::RegenerateAll | C::RegenerateSetup(_) | C::RegenerateProgram => "not regenerated",
        C::NewDocument | C::OpenProjectDialog | C::OpenProjectFile(_) | C::OpenProjectReadOnly(_) | C::OpenPicked(_) | C::OpenRecent(..) => "the document stays open",
        C::ActivateDocument(_) | C::CloseDocument(_) | C::Quit => "the document stays open",
        C::ChangeOperationKind { name, .. } if name == page => "the kind is not changed",
        C::Select(Some(n)) if n != page => "the page stays",
        C::PasteOperation { .. } => "not pasted", // it opens the page of the copy
        C::AddSetup { .. } | C::AddSetupFrom(_) => "setup not added", // it opens the page of the new setup
        C::SetOperationGeometry { name, .. } | C::ReplaceOperationGeometry { name, .. } if name == page => "the pick is not made", // the Source on the page first
        _ => return None,
    })
}

/// The commands that leave the caret in its field. Every other command waits for
/// the typed number (`State::run_queue`), so a new one is safe without an entry.
/// The watch of the model files and the work on a holder's mesh queue theirs by
/// themselves, while the user is halfway in a number; a delete from outside has
/// no use for a number of what it deletes.
pub(crate) fn leaves_the_caret(action: &CommandKind) -> bool {
    use CommandKind as C;
    matches!(action.act(), C::ImportFile(_) | C::SetComponentMesh(_) | C::DeleteOperation(_) | C::DeleteByName(_))
}

impl State {
    /// A door that reads the page, or leaves it, was pressed while a number is
    /// typed: the field ends now, and `door` runs in the frame after its
    /// number is in the draft. False (nothing held) when no number is typed.
    pub(crate) fn hold_for_typing(&mut self, door: impl FnOnce(&mut State) + Send + 'static) -> bool {
        if !self.op_page.typing {
            return false;
        }
        self.op_page.held.push(Box::new(door));
        self.op_page.end_typing = true;
        true
    }
}
