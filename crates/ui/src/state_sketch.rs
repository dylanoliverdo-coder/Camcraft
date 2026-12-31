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
    AddQuickOp, CommandError, DxfOptions, EditSketchRecipe, ImportDxf, ImportSvg, MoveChainsToLayer,
    MoveSketch, RecipePlacement, SplitSketch,
};
use camcraft_app::geometry::sketch_chains::ChainId;
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, free_name, seed_for_tool, seed_params};
use camcraft_app::sketch_data::SketchData;
use camcraft_app::sketch_recipe::SketchRecipe;
use camcraft_app::{model, sketch};
use camcraft_app::units::{MM_PER_INCH, Unit};
use flecs_ecs::prelude::World;

use super::{ErrorScope, State, TextDraft, TypedText};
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
    /// #7195: the typed texts made in this session, by the strokes each
    /// one gave, so a page can show and edit a text profile's string.
    pub(crate) typed: Vec<TypedText>,
}

impl State {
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
            // #6882: the one free-name rule, as the ribbon quick-add and
            // the MCP `add_quick_op`: refused by name when no serial is
            // free, by the same door as each fresh name.
            let name = free_name(&self.world, "Contour")
                .ok_or_else(|| CommandError::Invalid("no free name for Contour".into()))?;
            let mut params = seed_params(OpType::Contour.ordinal());
            if let Some(tool) = model::find_by_name(&self.world, tool).and_then(|e| model::tool_of(&self.world, &e)) {
                // #6882: the one seed chain, as the MCP `add_quick_op` applies it.
                seed_for_tool(&self.world, &mut params, &tool);
            }
            if let OpParams::Contour { top_z, bottom_z, .. } = &mut params {
                *top_z = Height::of(HeightReference::TopOfStock, 0.0);
                *bottom_z = Height::of(HeightReference::TopOfStock, -depth);
            }
            AddQuickOp::new(&self.world, recipe, &RecipePlacement::default(), &name, tool, params, Default::default())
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
