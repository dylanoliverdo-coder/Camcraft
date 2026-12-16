//! The command pattern: every persistent world mutation is an invertible
//! command, and the history is the single source of truth for undo/redo
//! (AGENTS.md). Parsing and validation happen at command *construction*, so
//! malformed input never enters the history ("validate early").

// M13.2: workpiece material + the feeds-and-speeds suggestion.
pub mod accessory;
pub mod batch;
mod history_undo;
pub mod builtin_vise;
pub mod cutting_data;
pub mod delete_entity;
pub mod duplicate_model;
pub mod fixture;
pub mod fixture_move;
pub mod fixture_plate;
// #2174: a fixture turned about a world axis (quarter turns, typed angles).
pub mod fixture_turn;
pub mod mod_vise;
// #832: edit and re-fit a placed mod vise pair.
pub mod mod_vise_edit;
pub mod import_fixture;
pub mod import_model;
// #1862: a DXF profile placed on a setup's stock, and its move on the stock face.
pub mod import_dxf;
pub mod import_svg;
pub mod move_sketch;
// #4581: move chains of a profile to a layer, split a profile into parts.
pub mod sketch_edit;
// #2679: typed text placed as a profile of engraving strokes.
pub mod insert_text;
pub mod sketch_recipe;
// #3072: typed text in an outline font placed as a profile of closed shapes.
pub mod insert_outline_text;
// #339 slice 6: a fixture library entry placed into a setup.
pub mod insert_fixture;
// #744: DXF/profile fixtures and STEP profile derivation.
pub mod profile_fixture;
pub mod load_machine;
// #561: locate the part in a fixture (or the fixture on the part) by mates.
pub mod locate;
pub mod align_model;
pub mod move_model;
pub mod operation;
pub mod post;
pub mod post_options;
pub mod post_script_options;
// #258: the document's program number and comment.
pub mod program_info;
// #155: Pause / Home entries of the operation list.
pub mod program_entry;
pub mod pattern_folder;
// M13.11: mesh repair (weld + fill holes) as one undo unit over UpdateModel.
pub mod repair_model;
// Issue #143: ribbon pins are saved with the project, so they are a command.
pub mod ribbon_pins;
pub mod select_entity;
pub mod set_stock;
pub mod stock_source_only;
pub mod stock_material;
pub mod setup;
pub mod setup_delete;
// #196: a setup's picked program offset.
pub mod setup_align;
mod align_stock;
pub mod setup_wcs;
// #343: a setup's own machine and post.
pub mod setup_mount;
pub mod setup_post_options;
// #821: a setup's stated nose-to-rotary figure (a raised rotary).
pub mod setup_nose;
// #3592: a setup's stated trunnion pivot and work datum.
pub mod setup_trunnion;
// #5455: a setup's stated WCS origin from its rotary pivot.
pub mod setup_wcs_pivot;
pub mod setup_workholding;
pub mod sheet_job;
// #3406: part-in-spindle mode and table tool stations.
pub mod part_in_spindle;
// #3196: face a block to height from numbers, one undo step.
pub mod face_to_size;
// #316: a setup placed relative to another (flip / turn presets).
pub mod setup_relative;
// #320: a setup's stock source.
pub mod setup_stock;
pub mod set_units;
// M6.1 C / #877: the theme, a user preference (not undoable, not saved
// with the project - `app::prefs` keeps it).
pub mod theme;
// M13.4 / #877: the viewer's colour-vision remap, the theme's twin.
pub mod color_vision;
pub mod set_wcs;
pub mod set_wcs_flip;
// #739: the WCS origin on a picked circle's centre.
pub mod wcs_circle;
pub mod tool;
// #368: a tool's modelled body.
pub mod tool_body;
pub mod tool_assembly;
// #6120: one-step creation of an indexable milling cutter from body + insert.
pub mod create_indexable_mill;
// #4339: standalone tools converted to component stacks in one step.
pub mod tool_convert;
// #3645: the undoable pull of a user library component.
pub mod component_sync;
// #3643: a component's body from a mesh file.
pub mod component_mesh;
// #4389: holder files - export, and the import as one undo step.
pub mod holder_file;
// #93 slice 2: a milling tool's drawn cutter outline.
pub mod tool_cutter;
// #300: a tool library file imported as one undo unit.
pub mod tool_import;
// #221: a tool's controller number.
pub mod tool_number;
pub mod update_model;
// #3915: picks follow their faces by SolidCraft name at a re-import.
pub mod update_model_follow;
// #2463: link a model to its source file, or unlink it.
pub mod model_group;
// #5985: named pick lists that operations can share.
pub mod shared_geometry;
pub mod model_link;
pub mod linked_model_update;
// #3691: a save into another folder keeps relative model links on their files.
pub mod model_link_rebase;
// #1339: a person vouches for a mesh of unknown fidelity.
pub mod vouch_fidelity;
// #547: a sinker electrode generated from a cavity's picked faces.
pub mod electrode;

use flecs_ecs::prelude::World;

pub use accessory::{AccessoryPlacement, InsertAccessory, SetAccessory};
pub use batch::BatchCommand;
pub use builtin_vise::{InsertVise, SetVise, VisePlacement};
pub use cutting_data::{ApplyCuttingData, SetWorkMaterial};
pub use delete_entity::DeleteEntity;
pub use duplicate_model::DuplicateModel;
pub use fixture::{
    AddFixtureModel, DeleteFixture, MoveFixture, SetFixtureFixed, TagFixture, UntagFixture,
};
pub use fixture_turn::TurnFixture;
pub use fixture_plate::{InsertPlate, PlaceOnPlate, PlatePlacement, SetPlate, SetPlateGrid};
pub use mod_vise::PlaceModVisePair;
pub use mod_vise_edit::{RefitModVise, SetModJaw};
pub use model_group::{CreateModelGroup, DeleteModelGroup, RenameModelGroup, SetModelGroupMembers};
pub use shared_geometry::{CreateGeometry, DeleteGeometry, RenameGeometry};
pub use import_fixture::ImportFixture;
pub use import_dxf::{DxfOptions, ImportDxf};
pub use import_svg::ImportSvg;
pub use import_model::ImportModel;
pub use insert_text::{InsertText, TextOptions};
pub use insert_outline_text::{InsertOutlineText, OutlineTextOptions};
pub use move_sketch::MoveSketch;
pub use sketch_edit::{MoveChainsToLayer, SplitSketch};
pub use sketch_recipe::{AddQuickOp, CreateSketchRecipe, EditSketchRecipe, RecipePlacement};
pub use insert_fixture::InsertFixture;
pub use profile_fixture::{DeriveFixtureProfile, InsertProfileFixture, SetFixtureProfile};
pub use load_machine::LoadMachine;
pub use locate::{Locate, LocateFixture, LocatePart};
pub use align_model::AlignModelToZPlane;
pub use move_model::MoveModel;
pub use operation::{
    ApplyCutRecipe, ChangeOperationKind, ClearToolpath, CreateOperation, DeleteOperation, EditOperationLinks,
    EditOperationParams, FinishedRound, GenRead, GenerateOperation, MarkOperationReviewed, PasteOperation,
    record_refusal, RecordGenerationFailure, RegenerateAll, RegenerateBatch, RegenerateRound, RenameOperation, ReorderOperation,
    FinishedProgramRound, ProgramBatch, ProgramRound, RegenerateProgram,
    SetOperationDoNotTouch, SetOperationGeometry, StagedGeneration,
};
// #4444: the live progress of a background generation, for the UI.
pub use camcraft_motion::progress::Progress as GenerationProgress;
pub use post::SelectPost;
pub use post_options::SetPostOptions;
pub use post_script_options::{
    PostSettingsEdit, SetPostScriptOptions, SetPostSettings, SetSetupPostScriptOptions,
};
pub use program_info::SetProgramInfo;
pub use program_entry::{AddProgramEntry, EditProgramEntry};
pub use pattern_folder::{
    CreatePatternFolder, DeletePatternFolder, EditPatternFolder, PatternEdit, SetPatternInstanceEnabled,
    SetPatternMembers,
};
pub use model_link::SetModelSource;
pub use linked_model_update::LinkedModelUpdate;
pub use model_link_rebase::RebaseModelLinks;
pub use repair_model::RepairModel;
pub use vouch_fidelity::VouchModelFidelity;
pub use ribbon_pins::SetRibbonPins;
pub use select_entity::SelectEntity;
pub use set_stock::SetStock;
pub use stock_source_only::SetStockSourceOnly;
pub use stock_material::SetStockMaterial;
pub use setup::{ActivateSetup, CreateSetup, DeleteSetup, SetOperationSetup};
pub use setup_align::AlignPartToSetup;
pub use setup_wcs::SetSetupWorkOffset;
pub use setup_mount::{SetSetupMachine, SetSetupPost};
pub use setup_post_options::SetSetupPostOptions;
pub use setup_nose::SetSetupNoseToAxis;
pub use setup_trunnion::SetSetupTrunnion;
pub use setup_wcs_pivot::SetSetupWcsFromPivot;
pub use setup_workholding::SetSetupWorkholdingRpm;
pub use sheet_job::SetSheetJob;
pub use part_in_spindle::{SetPartInSpindle, SetTableStation};
pub use face_to_size::{FaceToSize, FaceToSizeSpec};
pub use setup_relative::SetSetupRelative;
pub use setup_stock::SetSetupStockSource;
pub use set_units::SetUnits;
pub use theme::{check_theme, theme_of, theme_set};
pub use color_vision::{color_vision_of, color_vision_set};
pub use set_wcs::{BoxPoint, OriginAt, SetWcsOrigin, place_setup_origin};
pub use wcs_circle::SetWcsAtCircleCentre;
pub use set_wcs_flip::SetWcsFlip;
pub use tool::{AddTool, ChangeTool, DeleteTool, DuplicateTool, HolderPick, RenameTool};
pub use tool_body::{LatheBodySpec, SetToolBody, ToolBodySpec};
pub use tool_assembly::{DeleteDocumentComponent, EditDocumentComponent, SetToolAssembly, UpsertDocumentComponent};
pub use create_indexable_mill::CreateIndexableMill;
pub use component_sync::SyncDocumentComponent;
pub use component_mesh::{ComponentMeshFile, MeshJudge, SetComponentMesh};
pub use holder_file::{ImportHolders, export_holders};
pub use tool_convert::ConvertToComponents;
pub use tool_cutter::{ReshapeTool, SetToolCutter};
pub use tool_import::{ImportMode, ImportReport, ImportTools};
pub use electrode::ElectrodeFromFaces;
pub use tool_number::SetToolNumber;
pub use update_model::UpdateModel;

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("no entity named '{0}'")]
    NotFound(String),
    #[error("an entity named '{0}' already exists")]
    NameConflict(String),
    #[error("invalid parameters: {0}")]
    Invalid(String),
    /// A precondition the user can fix, said in plain English with what to
    /// do next (#1105): shown as is, with no "invalid parameters:" prefix.
    #[error("{0}")]
    Needs(String),
    #[error(transparent)]
    Import(#[from] crate::geometry::ImportError),
    #[error("'{0}' import is not supported yet; import a STEP, STL, or OBJ file instead")]
    UnsupportedType(String),
    /// #1862: the DXF file states no units and the caller stated none.
    /// The extents are in drawing units, so a caller can show them in
    /// each candidate unit before it asks. Clear it with a stated unit.
    #[error(
        "the DXF file states no units ($INSUNITS is absent or 0) - state \"mm\" or \"in\"; the drawing is {width} x {height} drawing units"
    )]
    DxfUnitsMissing { width: f64, height: f64 },
    /// #5148: the SVG file states no physical size and the caller stated
    /// no unit. As for `DxfUnitsMissing`, the extents are in drawing units
    /// so a caller can show them in each candidate unit before it asks.
    #[error(
        "the SVG file states no physical size (width and height in mm, cm, in, pt, pc or px) - state \"mm\" or \"in\" for one drawing unit; the drawing is {width} x {height} drawing units"
    )]
    SvgUnitsMissing { width: f64, height: f64 },
    /// #1862: every other refusal of a DXF import, in the reader's words.
    #[error("DXF import: {0}")]
    Dxf(String),
    /// #1880: a refusal of an SVG import, in the reader's words.
    #[error("SVG import: {0}")]
    Svg(String),
    #[error("could not generate the toolpath: {0}")]
    Machining(String),
    /// A [`Machining`](CommandError::Machining) refusal about one spot
    /// of the part (#261 part 2): `at` is world coordinates. Reads as
    /// `Machining` does.
    #[error("could not generate the toolpath: {msg}")]
    MachiningAt { msg: String, at: crate::geometry::Point3 },
    /// A [`Machining`](CommandError::Machining) refusal that handed back
    /// the moves it had built (#261 part 3), world coordinates, with the
    /// spot it names if any. Display-only: the moves are never cached,
    /// so the operation still has no toolpath. Reads as `Machining` does.
    #[error("could not generate the toolpath: {msg}")]
    MachiningGhost { msg: String, at: Option<crate::geometry::Point3>, ghost: crate::machining2d::Ghost },
}

impl CommandError {
    /// The spot a refused generation names, in world coordinates.
    #[must_use]
    pub fn location(&self) -> Option<crate::geometry::Point3> {
        match self {
            CommandError::MachiningAt { at, .. } => Some(*at),
            CommandError::MachiningGhost { at, .. } => *at,
            _ => None,
        }
    }

    /// The moves a refused generation had built (#261 part 3), for the
    /// viewport's diagnostic ghost - never a toolpath.
    #[must_use]
    pub fn ghost(&self) -> Option<&crate::machining2d::Ghost> {
        match self {
            CommandError::MachiningGhost { ghost, .. } => Some(ghost),
            _ => None,
        }
    }
}

pub trait Command {
    /// Forward effect.
    fn apply(&self, world: &World);
    /// Exact inverse of `apply`.
    fn invert(&self, world: &World);
    /// Refuse an inverse that would restore an invalid Face from a saved job.
    fn undo_refusal(&self) -> Option<&'static str> {
        None
    }
}

// Globally unique identities survive Undo/Redo but never a replacement edit or document.
fn next_history_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

use batch::GroupFrame;

pub(super) struct HistoryEntry {
    pub(super) id: u64,
    pub(super) label: Option<String>,
    pub(super) command: Box<dyn Command>,
}

/// Linear undo/redo over executed commands. Executing a fresh command clears
/// the redo stack (standard history semantics).
///
/// The history also knows whether the document has unsaved changes (#107):
/// `saved` is the undo depth at the last save or load. The document is
/// clean exactly when the current depth equals it - so undoing back to the
/// saved point is clean again, and redoing past it is dirty again. A fresh
/// command executed while the saved point sits on the redo stack discards
/// that state for good, so the saved point becomes unreachable (`None`).
pub struct History {
    done: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    groups: Vec<GroupFrame>,
    identity: u64,
    saved: Option<usize>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            done: Vec::new(),
            redo: Vec::new(),
            groups: Vec::new(),
            saved: Some(0),
            identity: next_history_id(),
        }
    }
}

impl History {
    pub fn execute(&mut self, world: &World, command: impl Command + 'static) {
        tracing::debug!(command = command_name(&command), "execute");
        if self.saved.is_some_and(|depth| depth > self.done.len()) {
            self.saved = None;
        }
        command.apply(world);
        self.done.push(HistoryEntry {
            id: next_history_id(),
            label: None,
            command: Box::new(command),
        });
        self.redo.clear();
    }

    /// Begin a labelled undo group (`BatchCommand`) so commands executed
    /// before [`Self::commit_group`] fold into one undo/redo step (#1942).
    pub fn begin_group(&mut self, label: impl Into<String>) {
        self.groups.push(GroupFrame {
            label: label.into(),
            start_len: self.done.len(),
        });
    }

    /// Fold commands executed since the matching [`Self::begin_group`] into
    /// one [`BatchCommand`] undo step. Empty groups add nothing and return `false`.
    pub fn commit_group(&mut self) -> bool {
        let Some(frame) = self.groups.pop() else {
            return false;
        };
        batch::commit_frame(frame, &mut self.done, &mut self.saved)
    }

    /// Close the innermost open group without collapsing its commands into one batch.
    pub fn cancel_group(&mut self) -> bool {
        self.groups.pop().is_some()
    }

    /// True while an undo group opened by [`Self::begin_group`] is active.
    #[must_use]
    pub fn in_group(&self) -> bool {
        !self.groups.is_empty()
    }

    /// Label of the top committed [`BatchCommand`], if any.
    #[must_use]
    pub fn top_label(&self) -> Option<&str> {
        self.done.last().and_then(|entry| entry.label.as_deref())
    }

    /// Id of the newest undo step, if any (#5890: the pick step a
    /// double-click folds into).
    #[must_use]
    pub fn top_id(&self) -> Option<u64> {
        self.done.last().map(|entry| entry.id)
    }

    /// Undo the newest step only when it is the step `id`; `false` and no
    /// change otherwise.
    pub fn undo_if_top(&mut self, world: &World, id: u64) -> bool {
        self.top_id() == Some(id) && self.undo(world)
    }

    /// Run a command without touching either stack. Selection is a command
    /// (AGENTS.md) but is deliberately not on the undo timeline.
    pub fn execute_ephemeral(world: &World, command: impl Command) {
        command.apply(world);
    }

    /// Drop all history; used when a document replaces the current one.
    /// The replacing document (blank or loaded) starts clean.
    pub fn clear(&mut self) {
        self.identity = next_history_id();
        self.done.clear();
        self.redo.clear();
        self.groups.clear();
        self.saved = Some(0);
    }

    /// Record the current position as the saved state (after a save or a
    /// load succeeded).
    pub fn mark_clean(&mut self) {
        self.saved = Some(self.done.len());
    }

    /// True when the document differs from the last save or load: the
    /// history position is not the recorded saved position.
    pub fn is_dirty(&self) -> bool {
        self.saved != Some(self.done.len())
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Number of committed commands currently on the undo stack.
    #[must_use]
    pub fn done_len(&self) -> usize {
        self.done.len()
    }

    /// Identity of the document timeline; clearing history starts a new timeline.
    #[must_use]
    pub fn identity(&self) -> u64 {
        self.identity
    }

    /// Exact committed entries, preserved by Undo/Redo and unique across replacement edits.
    #[must_use]
    pub fn done_entry_ids(&self) -> Vec<u64> {
        self.done.iter().map(|entry| entry.id).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.done.is_empty() && self.redo.is_empty()
    }
}

/// A command's short type name for the dispatch log (#163):
/// `camcraft_app::commands::set_wcs::SetWcsOrigin` reads `SetWcsOrigin`.
fn command_name<T>(_: &T) -> &'static str {
    let full = std::any::type_name::<T>();
    full.rsplit("::").next().unwrap_or(full)
}
