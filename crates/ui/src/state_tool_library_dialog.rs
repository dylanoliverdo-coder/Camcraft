//! #3892 (U1 of #3663): the tool library window's view state. The window
//! is open while `State::tool_library` is `Some`. Like the tool shape
//! window, it is ephemeral view state: never a command, never saved,
//! never undoable. The edits it starts ("Add", Import, Apply) are commands.
//! The search text (#4335) is `State::tool_search`: one for the pages. A new
//! visit starts without it, as the other two libraries do.
//! #3893 (U2): a tool open in the window has its OWN draft
//! ([`ToolEditorView`]). Properties keeps `State::tool_ui`, so the two can
//! show different tools and never write into each other's draft.
//! #3894 (U3): the editor's preview - the 3D model view (the default) or
//! the to-scale side view - and the 3D view's orbit are view state of the
//! window too ([`EditorFace`]).
//! #3895 (U4): the window's holder pick, gauge length and projection are
//! its own draft too ([`ToolEditorView::holder`]), and a change of the
//! stored tool's length re-seeds only that draft's projection (#808
//! item 2). The stored `HolderRef` changes only through Apply holder.
//! #3930 (U4b): the window's body import, placement and pieces are its
//! own draft too ([`ToolEditorView::body`]), so the Body section of the
//! window and the tool shape window never write into each other's draft.
//! #3896 (U5): the editor's cutting data ([`ToolSection::Cutting`]).
//! #3897 (U6): the window's page ([`LibraryPage`]), the Holders page's view
//! ([`HoldersView`]) and the preview's toggles ([`EditorFace`]).
//! #3898 (U7): the "My library" source ([`ToolSource::Library`]), the
//! component editor's draft and the open tool's stack draft
//! (`state_components`).
//! #7697: the editor's Delete asks first ([`ToolLibraryView::tool_delete_ask`]),
//! so the window owns every access to a document tool that the Browser's
//! per-tool rows had: open, edit and delete.
//! Provenance: our own view state, after the tool shape window's
//! `Option` pattern; no HSMWorks material involved.

use super::{ComponentDraft, ComponentsView, StackDraft, State, ToolBodyUi, ToolProfileUi, ToolUi, UiTarget};
use camcraft_app::model;

/// Which tools the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolSource {
    /// The tools of the open document.
    Document,
    /// The built-in catalog; each row can be added to the document.
    #[default]
    Catalog,
    /// #3898: the component library - the built-in components and the
    /// user's own file - and the document's component table.
    Library,
}

/// #3897 (U6): what the window shows - the tools or the holders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryPage {
    #[default]
    Tools,
    Holders,
}

/// #3897: the tool categories (`tool_library_dialog::categories`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolCategory {
    FlatEndMills,
    BallNose,
    BullNose,
    ChamferMills,
    ThreadSlotForm,
    Drills,
    Taps,
    BoringBars,
    /// #3573: reamers and counterbores.
    ReamersCounterbores,
    Turning,
    Probes,
    BeamAndWire,
}

/// #3893: the tool open in the window, with its own draft. `synced` is the
/// (name, `doc_version`) the draft was read at, the same key that
/// `State::sync_tool_ui` uses for Properties. Typing does not change
/// `doc_version`, so a draft is read again only after a command or when
/// another tool opens.
#[derive(Clone, Debug)]
pub struct ToolEditorView {
    pub draft: ToolUi,
    pub(super) synced: (String, u64),
    /// The form as first read, including the numbers on individual machines.
    pub(super) applied: Option<String>,
    pub(super) stored: Option<super::tool_drafts::StoredTool>,
    pub face: EditorFace,
    /// #3895: the window's holder draft (pick, gauge length, projection).
    pub holder: ToolProfileUi,
    /// #3930: the window's body draft (import, placement, pieces).
    pub body: ToolBodyUi,
    /// Flow v2 slice 36b: the draft of a tool that the document does not have
    /// yet, with the draft that it started from (in Debug form).
    pub fresh: Option<String>,
    /// #7414: the Tool tab row to focus at the next draw (a door's ask).
    pub focus: Option<&'static str>,
}

impl std::fmt::Debug for ToolBodyUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolBodyUi")
            .field("tool", &self.tool)
            .field("source", &self.source)
            .field("facets", &self.facets.len())
            .field("axis", &self.axis)
            .field("offset", &self.offset)
            .finish_non_exhaustive()
    }
}

/// The open tool library window.
#[derive(Clone, Debug, Default)]
pub struct ToolLibraryView {
    pub source: ToolSource,
    /// #3897: the tool list or the holder list.
    pub page: LibraryPage,
    /// Flow v2 slice 34a: the list pages (search, source, order, selection).
    pub shelf: ShelfView,
    /// #3897: the holder list and the open holder.
    pub holders: HoldersView,
    /// #3893: the tool open in the editor, which takes the whole window: the
    /// list comes back with "‹ List".
    pub editor: Option<ToolEditorView>,
    /// Flow v2 slice 38: the operation that the window was opened for.
    pub target: Option<super::ToolUse>,
    /// Two different cutters share a name. Keep the comparison until answered.
    pub(crate) choice: Option<Box<crate::egui_app::tool_library_dialog::pick::Choice>>,
    /// Flow v2 slice 36: where the user goes when the draft has landed, and
    /// the `doc_version` at which it was asked (`tool_library_dialog::leave`).
    pub leave: Option<(ToolLeave, u64)>,
    /// #7697: the tool a Delete in the editor asks about, by name. The
    /// question names it, and only its confirm queues `DeleteTool`.
    pub tool_delete_ask: Option<String>,
    /// #3898: the "My library" list's view.
    pub components: ComponentsView,
    /// #3898: the document component open in the component editor.
    pub component_edit: Option<ComponentDraft>,
    /// #3643: the mesh body draft of that component (judge, frames).
    pub component_mesh: Option<super::MeshDraft>,
    /// #3898: the component stack draft of the tool open in the editor.
    pub stack: Option<StackDraft>,
    /// #4337: the Recipes tab's derived lines.
    pub recipes: RecipesView,
    /// #4339: the "Convert to components" preview, while it is open.
    pub convert: Option<super::ConvertView>,
    /// #4370: the editor's typed new name (`state_tool_rename`).
    pub rename: Option<super::RenameDraft>,
    /// #6120: the "New indexable mill…" creation modal draft.
    pub indexable_mill: Option<super::IndexableMillDraft>,
    /// #6300: the reasons of this frame's drawn pages, for the Issues card.
    pub reasons: Vec<ToolReason>,
}

#[path = "state_tool_library_views.rs"]
mod views;
pub use views::{DerivedKey, EditorFace, HoldersView, PreviewMode, RecipesView, ShelfView, ToolLeave, ToolReason, ToolSection};

impl ToolLibraryView {
    /// The name of the tool open in the editor, if any.
    #[must_use]
    pub fn open_tool(&self) -> Option<&str> {
        self.editor.as_ref().map(|e| e.draft.name.as_str())
    }
}

impl State {
    /// Open the tool library window. An open window keeps its view; a new
    /// one starts on the document's tools, or on the catalog when the
    /// document has no tool yet. #3893: when Properties shows a tool, the
    /// new window opens that tool in its editor.
    pub(crate) fn open_tool_library(&mut self) {
        if self.tool_library.is_some() {
            return;
        }
        self.tool_search.clear();
        let source = if self.tool_names().is_empty() {
            ToolSource::Catalog
        } else {
            ToolSource::Document
        };
        // Flow v2 2.2: "Fits <setup>" is on when the window opens for a setup.
        let fits = camcraft_app::setup::active(&self.world).is_some();
        let mut shelf = ShelfView { fits, by_machine: true, ..ShelfView::default() };
        self.reload_my_tools();
        shelf.library.browse.source = crate::egui_app::tool_library_dialog::shelf_rows::start_source(self);
        shelf.library.browse.focus = source == ToolSource::Catalog;
        self.tool_library = Some(ToolLibraryView { source, shelf, ..ToolLibraryView::default() });
        // #3898: a new window reads the user library file again.
        self.reload_component_library();
        if let UiTarget::Tool(name) = &self.ui_target
            && !name.is_empty()
            && model::find_by_name(&self.world, name).is_some_and(|e| model::is_tool(&self.world, &e))
        {
            let name = name.clone();
            self.open_tool_in_library(&name);
        }
    }

    pub(crate) fn close_tool_library(&mut self) {
        self.tool_library = None;
    }

    /// #3893: open `name` in the window's editor, with a fresh draft that
    /// the next draw reads from the document. The document selection and
    /// the Properties subject do not change.
    pub(crate) fn open_tool_in_library(&mut self, name: &str) {
        self.open_tool_library();
        let Some(view) = self.tool_library.as_mut() else {
            return;
        };
        let face = view.editor.as_ref().map(|e| e.face).unwrap_or_default();
        view.source = ToolSource::Document;
        view.page = LibraryPage::Tools;
        view.rename = None;
        view.leave = None;
        // Flow v2 slice 36: the list shows its row on the way back.
        view.shelf.document.selected = Some(name.to_owned());
        view.shelf.document.reveal = Some(name.to_owned());
        // #7697: a question about another tool drops with its subject.
        view.tool_delete_ask = None;
        view.editor = Some(ToolEditorView {
            draft: ToolUi { name: name.to_owned(), ..ToolUi::default() },
            // An empty name never matches, so the first draw reads the tool.
            synced: (String::new(), self.doc_version),
            applied: None,
            stored: None,
            face,
            holder: ToolProfileUi::default(),
            body: ToolBodyUi::default(),
            fresh: None,
            focus: None,
        });
    }

    /// Flow v2 slice 36b: open the window's editor on a numbered draft of a
    /// new tool. Nothing is queued until "Add tool".
    pub(crate) fn new_tool_in_library(&mut self) {
        let draft = self.new_tool_draft();
        self.open_tool_in_library(&draft.name);
        if let Some(view) = self.tool_library.as_mut() {
            view.shelf.document.selected = None;
            view.shelf.document.reveal = None;
            if let Some(e) = view.editor.as_mut() {
                e.synced = (draft.name.clone(), self.doc_version);
                e.fresh = Some(format!("{draft:?}"));
                e.draft = draft;
            }
        }
    }

    /// Whether the open editor holds a tool that is not in the document yet.
    #[must_use]
    pub(crate) fn library_draft_is_new(&self) -> bool {
        self.tool_library.as_ref().and_then(|v| v.editor.as_ref()).is_some_and(|e| e.fresh.is_some())
    }

    /// #3897: show the holder list (or the tool list) of the window. The
    /// open tool and the open holder stay for the next visit.
    pub(crate) fn show_library_page(&mut self, page: LibraryPage) {
        self.open_tool_library();
        if let Some(view) = self.tool_library.as_mut() {
            (view.page, view.shelf.whole) = (page, None);
        }
    }

    /// #3897: show the built-in holder `name`, selected, on the Holders page
    /// (`None` selects none).
    pub(crate) fn open_holder_in_library(&mut self, name: Option<&str>) {
        self.show_library_page(LibraryPage::Holders);
        if let Some(view) = self.tool_library.as_mut() {
            view.holders.open = name.map(str::to_owned);
            view.holders.mine = None;
            view.holders.reveal = true;
        }
    }

    /// #3893: close the editor; the window shows the full list again.
    pub(crate) fn close_tool_in_library(&mut self) {
        if let Some(view) = self.tool_library.as_mut() {
            view.editor = None;
            view.leave = None;
            view.rename = None;
            view.tool_delete_ask = None;
        }
    }

    /// #4340: copy the stored tool `name` (with its holder and component
    /// stack) as one `DuplicateTool`, then open the copy in the editor. A
    /// refusal (no free tool number) is said by name; nothing changes.
    pub(crate) fn run_duplicate_tool(&mut self, name: &str) {
        match camcraft_app::commands::DuplicateTool::new(&self.world, name) {
            Ok(command) => {
                let (copy, number) = (command.name().to_owned(), command.number());
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("tool {copy} added (T{number}) - a copy of {name}");
                self.open_tool_in_library(&copy);
            }
            Err(err) => self.refuse(super::ErrorScope::Tool, format!("tool not duplicated: {err}")),
        }
    }

    /// Re-read only when commands have run. Compare the same fields as the
    /// form, including the numbers kept separately from the geometry.
    fn stored_form(&self, name: &str) -> Option<String> {
        let entity = model::find_by_name(&self.world, name)?;
        let tool = model::tool_of(&self.world, &entity)?;
        let mut applied = ToolUi::from_tool(name, &tool, true);
        applied.number = model::tool_number_of(&self.world, &entity).unwrap_or(0);
        // As with a fresh draft, Debug includes every field and exact floats.
        Some(format!("{applied:?}"))
    }

    /// The document may have advanced without touching this tool. In that
    /// case an edit still belongs to this editor, even before its next draw.
    #[must_use]
    pub(crate) fn library_fields_changed(&self) -> bool {
        let Some(e) = self.tool_library.as_ref().and_then(|v| v.editor.as_ref()) else {
            return false;
        };
        let Some(start) = &e.applied else { return false };
        e.synced.0 == e.draft.name && *start != format!("{:?}", e.draft)
            && (e.synced.1 == self.doc_version || self.stored_form(&e.draft.name).as_ref() == Some(start))
    }

    /// #3893: run `f` with the window's draft in `tool_ui` (and its sync
    /// key in `tool_synced`; #3895: its holder draft in `tool_profile_ui`;
    /// #3930: its body draft in `tool_body_ui`),
    /// then put Properties' drafts back. The shared
    /// row and Apply helpers read `tool_ui`; this lets them serve the
    /// window without a copy, while the two drafts stay apart. `f` also
    /// gets the editor's view state (tab, preview, orbit). `None` when no
    /// tool is open in the window.
    pub(crate) fn with_library_draft<R>(
        &mut self,
        f: impl FnOnce(&mut State, &mut EditorFace) -> R,
    ) -> Option<R> {
        let mut editor = self.tool_library.as_mut().and_then(|v| v.editor.take())?;
        self.follow_document(&mut editor);
        std::mem::swap(&mut self.tool_ui, &mut editor.draft);
        std::mem::swap(&mut self.tool_synced, &mut editor.synced);
        std::mem::swap(&mut self.tool_profile_ui, &mut editor.holder);
        std::mem::swap(&mut self.tool_body_ui, &mut editor.body);
        // A new tool has no tool of the document to follow, also when its
        // typed name is taken.
        if editor.fresh.is_none()
            && (self.tool_synced.0 != self.tool_ui.name || self.tool_synced.1 != self.doc_version)
        {
            self.sync_tool_ui();
            editor.applied = self.tool_ui.exists.then(|| format!("{:?}", self.tool_ui));
        }
        let out = f(self, &mut editor.face);
        std::mem::swap(&mut self.tool_ui, &mut editor.draft);
        std::mem::swap(&mut self.tool_synced, &mut editor.synced);
        std::mem::swap(&mut self.tool_profile_ui, &mut editor.holder);
        std::mem::swap(&mut self.tool_body_ui, &mut editor.body);
        if let Some(view) = self.tool_library.as_mut()
            && view.editor.is_none()
        {
            view.editor = Some(editor);
        }
        Some(out)
    }
}
