//! Stock quick operations and recipe dimension edits (#4464). The fields
//! hold drafts, and each button queues one undoable command.
//!
//! Provenance: our own form over CamCraft's #3194 recipe commands and the
//! shared property rows. No vendor material consulted.

use egui::Ui;

use camcraft_app::commands::CommandError;
use camcraft_app::sketch_recipe::{MAX_SIDES, PolygonSize, SketchRecipe};
use camcraft_app::units::Unit;

use crate::state::{CommandKind, State};

use super::fields::{combo, combo_owned, num_valid, numeric};
use super::layout::{CTRL_W, button_enabled, prop_row, text_row};

pub(super) mod hole_pattern;
pub(super) mod hole_pattern_run;

pub(super) const GROUP: &str = "Quick op";

const SHAPES: [&str; 4] = ["Rectangle", "Circle", "Obround", "Polygon"];
const INITIAL_RECIPES: [SketchRecipe; 4] = [
    SketchRecipe::Rectangle {
        width: 20.0,
        height: 10.0,
        corner_radius: 0.0,
    },
    SketchRecipe::Circle { diameter: 10.0 },
    SketchRecipe::Obround {
        length: 20.0,
        width: 10.0,
    },
    SketchRecipe::Polygon {
        sides: 6,
        diameter: 10.0,
        size: PolygonSize::AcrossFlats,
    },
];

#[derive(Clone)]
struct RecipeDraft {
    shape: SketchRecipe,
    sides: String,
}

impl RecipeDraft {
    fn new(shape: SketchRecipe) -> Self {
        let sides = match shape {
            SketchRecipe::Polygon { sides, .. } => sides.to_string(),
            _ => String::new(),
        };
        Self { shape, sides }
    }

    fn recipe(&self) -> Result<SketchRecipe, CommandError> {
        // A text draft keeps negative, fractional and oversized counts as
        // entered. DragValue over u32 would silently clamp or round them.
        match self.shape {
            SketchRecipe::Polygon { diameter, size, .. } => {
                let entered = self.sides.trim();
                let sides = entered.parse().map_err(|_| {
                    CommandError::Invalid(format!(
                        "a polygon needs 3 to {MAX_SIDES} sides, not {entered}"
                    ))
                })?;
                Ok(SketchRecipe::Polygon {
                    sides,
                    diameter,
                    size,
                })
            }
            shape => Ok(shape),
        }
    }

    fn fields(&mut self, ui: &mut Ui, units: Unit) -> bool {
        let mut valid = true;
        let mut length = |ui: &mut Ui, label: &str, value: &mut f64| {
            valid &= prop_row(ui, label, |ui| num_valid(ui, units, value));
        };
        match &mut self.shape {
            SketchRecipe::Rectangle {
                width,
                height,
                corner_radius,
            } => {
                length(ui, "Width (X)", width);
                length(ui, "Height (Y)", height);
                length(ui, "Corner radius", corner_radius);
            }
            SketchRecipe::Circle { diameter } => length(ui, "Diameter", diameter),
            SketchRecipe::Obround {
                length: overall,
                width,
            } => {
                length(ui, "Length", overall);
                length(ui, "Width", width);
            }
            SketchRecipe::Polygon { diameter, size, .. } => {
                text_row(ui, "Sides", &mut self.sides, "recipe_sides", CTRL_W);
                let mut measure = usize::from(*size == PolygonSize::AcrossCorners);
                prop_row(ui, "Measure", |ui| {
                    combo(
                        ui,
                        "recipe_measure",
                        &mut measure,
                        &["Across flats", "Across corners"],
                    );
                });
                *size = if measure == 0 {
                    PolygonSize::AcrossFlats
                } else {
                    PolygonSize::AcrossCorners
                };
                length(ui, "Polygon size", diameter);
            }
        }
        valid
    }
}

#[derive(Clone)]
struct QuickOpDraft {
    shape: usize,
    recipes: [RecipeDraft; 4],
    tool: String,
    depth: f64,
}

impl Default for QuickOpDraft {
    fn default() -> Self {
        Self {
            shape: 0,
            recipes: INITIAL_RECIPES.map(RecipeDraft::new),
            tool: String::new(),
            depth: 1.0,
        }
    }
}

pub(super) fn group_body(ui: &mut Ui, state: &mut State) {
    let _span = crate::frame_cost::span("ui/properties.stock.quick_op");
    ui.push_id(("stock_quick_op", state.history.identity()), |ui| {
        let units = state.units();
        let id = ui.make_persistent_id("draft");
        let mut draft = ui
            .data(|data| data.get_temp::<QuickOpDraft>(id))
            .unwrap_or_default();
        prop_row(ui, "Profile shape", |ui| {
            combo(ui, "quick_op_shape", &mut draft.shape, &SHAPES)
        });
        let recipe = &mut draft.recipes[draft.shape];
        let dimensions_valid = ui.push_id(draft.shape, |ui| recipe.fields(ui, units)).inner;

        let tools = state.tool_names();
        let mut index = tools
            .iter()
            .position(|name| name == &draft.tool)
            .unwrap_or(0);
        prop_row(ui, "Tool", |ui| {
            ui.add_enabled_ui(!tools.is_empty(), |ui| {
                combo_owned(ui, "quick_op_tool", &mut index, &tools)
            });
        });
        let depth_valid = prop_row(ui, "Depth", |ui| num_valid(ui, units, &mut draft.depth));
        let tool = tools.get(index);
        let disabled_help = if tool.is_none() {
            "Add a document tool on the Tools page first"
        } else {
            "Correct the highlighted numbers first"
        };
        let add = button_enabled(
            ui,
            tool.is_some() && dimensions_valid && depth_valid,
            "Add quick op",
        )
        .on_hover_text("Add a profile on the stock top and a 2D Contour at the depth below it")
        .on_disabled_hover_text(disabled_help);
        if let Some(tool) = tool {
            draft.tool.clone_from(tool);
            if add.clicked() {
                state.pending.push_back(CommandKind::AddQuickOp {
                    recipe: recipe.recipe(),
                    tool: tool.clone(),
                    depth: draft.depth,
                });
            }
        }
        ui.data_mut(|data| data.insert_temp(id, draft));
    });
}

pub(super) fn recipe_fields(
    ui: &mut Ui,
    state: &mut State,
    name: &str,
    entity_id: u64,
    recipe: SketchRecipe,
) {
    let _span = crate::frame_cost::span("ui/properties.stock.recipe");
    ui.push_id(
        (
            "stock_recipe",
            state.history.identity(),
            entity_id,
            name,
            recipe.shape(),
        ),
        |ui| {
            let id = ui.make_persistent_id("shape_draft");
            // An edit, Undo or Redo can change what the row is based on.
            let mut draft = ui
                .data(|data| data.get_temp::<(SketchRecipe, RecipeDraft)>(id))
                .filter(|(original, _)| *original == recipe)
                .map_or_else(|| RecipeDraft::new(recipe), |(_, draft)| draft);
            let dimensions_valid = draft.fields(ui, state.units());
            let edited = draft.recipe();
            let changed = !edited.as_ref().is_ok_and(|candidate| *candidate == recipe);
            let enabled = dimensions_valid && (changed || numeric::editing(ui));
            if button_enabled(ui, enabled, "Apply recipe").clicked() && changed {
                state.pending.push_back(CommandKind::EditSketchRecipe {
                    name: name.to_owned(),
                    recipe: edited,
                });
            }
            if changed {
                ui.data_mut(|data| data.insert_temp(id, (recipe, draft)));
            } else {
                ui.data_mut(|data| data.remove::<(SketchRecipe, RecipeDraft)>(id));
            }
        },
    );
}
