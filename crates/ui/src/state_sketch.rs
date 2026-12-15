//! DXF and SVG profiles from the UI (#1863, #5148): the Stock page's "Add
//! DXF profile…" door and a viewport drop place a drawing on the active
//! setup's stock through one undoable `ImportDxf`, or `ImportSvg` for a
//! `.svg` file; a drawing that states no unit (a DXF without `$INSUNITS`,
//! an SVG without a physical size) opens the units prompt and lands only
//! on the user's answer; a placement edit is one
//! `MoveSketch`. Nothing here guesses a unit or writes the world outside
//! the history.
//!
//! Provenance: our own UI state over this repo's #1862 and #1880 commands
//! (`ImportDxf`, `ImportSvg`, `MoveSketch`); no vendor material consulted.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use camcraft_app::commands::{
    AddQuickOp, CommandError, DxfOptions, EditSketchRecipe, ImportDxf, ImportSvg, InsertText, MoveChainsToLayer,
    MoveSketch, RecipePlacement, SplitSketch, TextOptions,
};
use camcraft_app::geometry::{Point3, transform_inverse_point};
use camcraft_app::geometry::sketch_chains::ChainId;
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, seed_params};
use camcraft_app::sketch_data::SketchData;
use camcraft_app::sketch_recipe::SketchRecipe;
use camcraft_app::{cutting_rows, model, setup, sketch};
use camcraft_app::units::{MM_PER_INCH, Unit};
use flecs_ecs::prelude::World;

use super::{ErrorScope, State, UiTarget};
use crate::file_dialog::FileDialog;

/// Where a DXF drawing comes from: a file on disk, or the bytes a drop
/// or a browser picker handed over with the file's name.
#[derive(Clone, Debug)]
pub enum DxfSource {
    Path(PathBuf),
    Bytes { name: String, data: Arc<[u8]> },
}

impl DxfSource {
    /// The file name the user knows the drawing by.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            DxfSource::Path(p) => {
                p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
            }
            DxfSource::Bytes { name, .. } => name.clone(),
        }
    }

    /// #5148: is the drawing an SVG by its file name's extension (any
    /// case)? Every other drawing is read as DXF, whose reader refuses a
    /// file that is not one.
    #[must_use]
    pub fn is_svg(&self) -> bool {
        let path = match self {
            DxfSource::Path(p) => p.as_path(),
            DxfSource::Bytes { name, .. } => std::path::Path::new(name),
        };
        path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    }

    /// The drawing format the user sees in a status line: `SVG` or `DXF`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        if self.is_svg() { "SVG" } else { "DXF" }
    }
}

/// #5148: the one undoable import that places a drawing, by its format.
enum PlaceDrawing {
    Dxf(ImportDxf),
    Svg(ImportSvg),
}

/// A drawing that states no unit, held until the user answers.
#[derive(Clone, Debug)]
pub struct DxfUnitsPrompt {
    pub source: DxfSource,
    /// The setup that was active when the drawing was dropped or picked.
    pub setup: Option<String>,
    /// The drawing's extents in its own (unknown) units.
    pub width: f64,
    pub height: f64,
}

/// The Stock page's placement drafts, one per profile name: X, Y in mm
/// and the angle in degrees. A profile without a draft shows the world.
#[derive(Clone, Debug, Default)]
pub struct SketchUi {
    pub drafts: BTreeMap<String, [f64; 3]>,
    /// #5049: the chains ticked on each profile's row, for "Move chains to layer".
    pub chain_picks: BTreeMap<String, BTreeSet<ChainId>>,
    /// #5049: the target layer typed on each profile's row.
    pub layer_drafts: BTreeMap<String, String>,
    pub(crate) text: Option<TextDraft>,
}

/// Unsaved text and placement for the stock page that opened the form.
#[derive(Clone, Debug)]
pub(crate) struct TextDraft {
    pub setup: Option<String>,
    pub options: TextOptions,
    pub picking: bool,
}

impl State {
    pub(crate) fn start_text_profile(&mut self) {
        self.sketch_ui.text = Some(TextDraft {
            setup: setup::active(&self.world),
            options: TextOptions {
                text: String::new(),
                height: 5.0,
                letter_spacing: 0.0,
                x: 0.0,
                y: 0.0,
                angle_deg: 0.0,
                name: None,
            },
            picking: false,
        });
    }

    pub(crate) fn sweep_text_profile(&mut self) {
        if let Some(draft) = &self.sketch_ui.text
            && (!self.properties_shown || self.pane_target() != UiTarget::Stock || draft.setup != setup::active(&self.world))
        {
            self.sketch_ui.text = None;
        }
    }

    pub(crate) fn text_pick_collecting(&self) -> bool {
        self.sketch_ui.text.as_ref().is_some_and(|draft| draft.picking)
    }

    pub(crate) fn take_text_pick(&mut self, [x, y, z]: [f64; 3]) {
        let Some(draft) = self.sketch_ui.text.as_mut() else {
            return;
        };
        let local = sketch::face_frame(&self.world, draft.setup.as_deref())
            .map(|face| transform_inverse_point(Point3::new(x, y, z), face.pos, face.rot));
        let Some(local) = local.filter(|p| p.is_finite() && p.z.abs() < 1e-5) else {
            *self.status = "Click the top face of the stock".into();
            return;
        };
        draft.options.x = local.x;
        draft.options.y = local.y;
        draft.picking = false;
        *self.status = "Text position set on the stock top".into();
    }

    pub(crate) fn insert_text_profile(&mut self, setup: Option<&str>, options: &TextOptions) {
        if setup::active(&self.world).as_deref() != setup {
            self.refuse(ErrorScope::Setup, "Text profile not placed: the active setup changed".into());
            return;
        }
        match InsertText::new(&self.world, setup, options) {
            Ok(cmd) => {
                *self.status = format!(
                    "Placed {} on the stock top. Select it as the source of an Engrave operation.",
                    cmd.name()
                );
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                self.sketch_ui.text = None;
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("Text profile not placed: {err}")),
        }
    }

    /// "Add DXF profile…": a native `.dxf` / `.svg` picker (#5148), then
    /// the import.
    pub fn add_dxf_profile_dialog(&mut self) {
        if self.refuse_in_browser(crate::browser_files::NEEDS_PICKER) {
            return;
        }
        let Some(path) = FileDialog::new()
            .set_title("Add DXF or SVG profile")
            .add_filter("DXF or SVG drawing", &["dxf", "svg"])
            .pick_file()
        else {
            return;
        };
        self.import_dxf(DxfSource::Path(path), None);
    }

    /// Place `source` on the active setup's stock: one `ImportDxf`, or one
    /// `ImportSvg` for a `.svg` file (#5148). A drawing with no unit and
    /// no `units` opens the units prompt.
    pub fn import_dxf(&mut self, source: DxfSource, units: Option<Unit>) {
        let setup = camcraft_app::setup::active(&self.world);
        self.import_dxf_in(source, setup, units);
    }

    fn import_dxf_in(&mut self, source: DxfSource, setup: Option<String>, units: Option<Unit>) {
        let options = DxfOptions { units, ..DxfOptions::default() };
        let (world, at) = (&self.world, setup.as_deref());
        let built = match (&source, source.is_svg()) {
            (DxfSource::Path(p), false) => ImportDxf::new(world, at, p, &options).map(PlaceDrawing::Dxf),
            (DxfSource::Bytes { name, data }, false) => {
                ImportDxf::from_bytes(world, at, name, data, &options).map(PlaceDrawing::Dxf)
            }
            (DxfSource::Path(p), true) => ImportSvg::new(world, at, p, &options).map(PlaceDrawing::Svg),
            (DxfSource::Bytes { name, data }, true) => {
                ImportSvg::from_bytes(world, at, name, data, &options).map(PlaceDrawing::Svg)
            }
        };
        let kind = source.kind();
        match built {
            Ok(cmd) => {
                let (name, line) = match &cmd {
                    PlaceDrawing::Dxf(c) => (c.name().to_owned(), summary_line(kind, c.name(), c.setup(), c.data())),
                    PlaceDrawing::Svg(c) => (c.name().to_owned(), summary_line(kind, c.name(), c.setup(), c.data())),
                };
                match cmd {
                    PlaceDrawing::Dxf(c) => self.history.execute(&self.world, c),
                    PlaceDrawing::Svg(c) => self.history.execute(&self.world, c),
                }
                self.doc_version += 1;
                let warning = off_stock_warning(&self.world, self.units(), &name);
                *self.status = super::locate_ui::with_warning(line, warning);
            }
            Err(CommandError::DxfUnitsMissing { width, height } | CommandError::SvgUnitsMissing { width, height }) => {
                *self.status = format!("{}: the drawing states no units - choose Millimeters or Inches", source.label());
                self.dxf_units_prompt = Some(DxfUnitsPrompt { source, setup, width, height });
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("{kind} profile not placed: {err}")),
        }
    }

    /// The units prompt's answer: a unit places the held drawing in the
    /// setup that was active at the drop, `None` (Cancel) places nothing.
    pub fn resolve_dxf_units(&mut self, units: Option<Unit>) {
        let Some(prompt) = self.dxf_units_prompt.take() else {
            return;
        };
        match units {
            Some(u) => self.import_dxf_in(prompt.source, prompt.setup, Some(u)),
            None => *self.status = format!("{} not placed: no units chosen", prompt.source.label()),
        }
    }

    /// Place profile `name` at (`x`, `y`) mm on its stock face, turned
    /// `angle_deg`: one `MoveSketch`.
    pub fn move_sketch(&mut self, name: &str, x: f64, y: f64, angle_deg: f64) {
        match MoveSketch::new(&self.world, name, x, y, angle_deg) {
            Ok(cmd) => {
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                self.sketch_ui.drafts.remove(name);
                let warning = off_stock_warning(&self.world, self.units(), name);
                *self.status = super::locate_ui::with_warning(
                    format!("placed {name} at X {x}, Y {y}, {angle_deg} deg on the stock top"),
                    warning,
                );
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("DXF profile not moved: {err}")),
        }
    }

    /// Move `chains` of profile `name` to `layer` (made when new): one
    /// `MoveChainsToLayer` (#5049). A refusal shows as its own text.
    pub fn move_chains_to_layer(&mut self, name: &str, chains: &[ChainId], layer: &str) {
        if chains.is_empty() {
            self.refuse(ErrorScope::Setup, format!("DXF profile chains not moved: no chain of {name} is ticked"));
            return;
        }
        match MoveChainsToLayer::new(&self.world, name, chains, layer) {
            Ok(cmd) => {
                let count = cmd.moved().len();
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                self.sketch_ui.chain_picks.remove(name);
                *self.status = format!("moved {count} chain(s) of {name} to layer {layer}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("DXF profile chains not moved: {err}")),
        }
    }

    /// Split profile `name` into one profile for each part: one
    /// `SplitSketch` (#5049). A refusal shows as its own text.
    pub fn split_sketch(&mut self, name: &str) {
        match SplitSketch::new(&self.world, name) {
            Ok(cmd) => {
                let parts: Vec<String> = cmd.parts().map(str::to_owned).collect();
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                self.sketch_ui.chain_picks.remove(name);
                self.sketch_ui.drafts.remove(name);
                *self.status = format!("split {name} into {}", parts.join(", "));
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("DXF profile not split: {err}")),
        }
    }

    /// Place a recipe and a Contour on the active stock in one history step.
    pub(super) fn add_quick_op(&mut self, recipe: Result<SketchRecipe, CommandError>, tool: &str, depth: f64) {
        let built = recipe.and_then(|recipe| {
            if !depth.is_finite() || depth <= 0.0 {
                return Err(CommandError::Needs(format!(
                    "\"depth\" must be a positive number of mm, got {depth}"
                )));
            }
            let name = (1..)
                .map(|n| format!("Contour{n}"))
                .find(|name| model::find_by_name(&self.world, name).is_none())
                .unwrap_or_else(|| "Contour".to_owned());
            let mut params = seed_params(OpType::Contour.ordinal());
            if let Some(tool) = model::find_by_name(&self.world, tool).and_then(|e| model::tool_of(&self.world, &e)) {
                cutting_rows::seed_feed_for_tool(&self.world, &mut params, &tool);
            }
            if let OpParams::Contour { top_z, bottom_z, .. } = &mut params {
                *top_z = Height::of(HeightReference::TopOfStock, 0.0);
                *bottom_z = Height::of(HeightReference::TopOfStock, -depth);
            }
            AddQuickOp::new(&self.world, recipe, &RecipePlacement::default(), &name, tool, params)
        });
        match built {
            Ok(cmd) => {
                *self.status = format!("added {} on {}", cmd.operation(), cmd.profile());
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
            }
            Err(err) => self.refuse(ErrorScope::Setup, err.to_string()),
        }
    }

    pub(super) fn edit_sketch_recipe(&mut self, name: &str, recipe: Result<SketchRecipe, CommandError>) {
        match recipe.and_then(|recipe| EditSketchRecipe::new(&self.world, name, recipe)) {
            Ok(cmd) => {
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                *self.status = format!("updated recipe for {name}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, err.to_string()),
        }
    }
}

/// The import summary for the status line: units, layers, chains, and
/// what the reader skipped, by entity type. `kind` is the drawing format
/// (`DXF` or `SVG`, #5148).
#[must_use]
pub fn summary_line(kind: &str, name: &str, setup: Option<&str>, data: &SketchData) -> String {
    let units = data.units();
    let unit_note = if units.overridden() { "as chosen" } else { "from the file" };
    let chains = data.chains();
    let skipped = data.skipped_total();
    let kinds: Vec<String> = data.summary().skipped.iter().map(|(k, n)| format!("{k} {n}")).collect();
    let skipped_text =
        if kinds.is_empty() { format!("{skipped} skipped") } else { format!("{skipped} skipped ({})", kinds.join(", ")) };
    let rejected = if chains.rejected.is_empty() { String::new() } else { format!(", {} not chained", chains.rejected.len()) };
    let layers = data.layers().len();
    format!(
        "placed {kind} profile {name} on the stock of {}: {:?} {unit_note}, {layers} layer{}, {} closed and {} open chains{rejected}, {skipped_text}",
        setup.map_or_else(|| "the document".to_owned(), |s| format!("setup {s}")),
        units.applied,
        if layers == 1 { "" } else { "s" },
        chains.closed.len(),
        chains.open.len(),
    )
}

/// Off-stock warning formatted for UI labels and status lines.
#[must_use]
pub(crate) fn off_stock_warning(world: &World, unit: Unit, name: &str) -> Option<String> {
    let mm = sketch::profile_off_stock_mm(world, name)?;
    Some(match unit {
        Unit::Millimeters => sketch::off_stock_warning_text(name, mm),
        Unit::Inches => format!(
            "profile '{name}' extends {} in ({} mm) off the stock top",
            sketch::format_mm(mm / MM_PER_INCH),
            sketch::format_mm(mm),
        ),
    })
}
