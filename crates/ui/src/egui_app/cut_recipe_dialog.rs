//! Save and apply recipes from the browser context menu and from
//! Operations > Apply Cut Recipe…, in the kit Window (#5958).
//! Provenance: our own dialog over CamCraft's recipe library and command.

use std::path::PathBuf;

use camcraft_app::cut_recipe::{self, CutRecipe, LibraryError};
use camcraft_app::operation::SrcRef;
use camcraft_app::{model, sketch};
use egui::{Context, Id, ScrollArea, Ui};

use crate::egui_app::{error_text, kit_window, layout};
use solidcraft_ui_kit::Action;
use crate::state::{CommandKind, GeoPick, State, UiTarget};

#[derive(Clone)]
enum Dialog {
    Save(SaveDraft),
    Apply(ApplyDraft),
}

#[derive(Clone)]
struct SaveDraft {
    operation: String,
    name: String,
    focus_name: bool,
    replace: Option<Box<CutRecipe>>,
    error: Option<String>,
}

#[derive(Clone)]
struct ApplyDraft {
    recipes: Result<Vec<CutRecipe>, String>,
    selected: Option<usize>,
    pick: Option<(SrcRef, String)>,
    /// The recipe being renamed: its name and the typed new name (#6301).
    rename: Option<(String, String)>,
    /// The recipe that waits for its Delete answer (#6301).
    delete: Option<String>,
    error: Option<String>,
}

#[path = "cut_recipe_prompts.rs"]
pub(in crate::egui_app) mod prompts;

fn draft_id() -> Id {
    Id::unique("cut-recipe-draft")
}

#[cfg(test)]
pub(in crate::egui_app) fn set_test_library_path(ctx: &Context, path: PathBuf) {
    ctx.data_mut(|data| data.insert_temp(Id::unique("cut-recipe-test-library"), path));
}

fn library_path(_ctx: &Context) -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(path) = _ctx.data(|data| data.get_temp(Id::unique("cut-recipe-test-library"))) {
        return Ok(path);
    }
    cut_recipe::user_dir()
        .map(|dir| cut_recipe::library_path(&dir))
        .ok_or_else(|| {
            format!(
                "no user folder for the recipe library - set {}",
                cut_recipe::ENV_VAR
            )
        })
}

pub(in crate::egui_app) fn open_save(ctx: &Context, operation: &str) {
    let draft = SaveDraft {
        operation: operation.to_owned(),
        name: String::new(),
        focus_name: true,
        replace: None,
        error: None,
    };
    ctx.data_mut(|data| data.insert_temp(draft_id(), Some(Dialog::Save(draft))));
}

pub(in crate::egui_app) fn open_apply(ctx: &Context, state: &State) {
    if prompts::is_open(ctx) { return; } // a cut recipe window is open: its draft stays
    let recipes = library_path(ctx).and_then(|path| cut_recipe::load(&path).map_err(|e| e.to_string()));
    let draft = ApplyDraft {
        recipes,
        selected: None,
        pick: current_pick(state),
        rename: None,
        delete: None,
        error: None,
    };
    ctx.data_mut(|data| data.insert_temp(draft_id(), Some(Dialog::Apply(draft))));
}

fn current_pick(state: &State) -> Option<(SrcRef, String)> {
    // Feature picks update the open operation while leaving the selected model in place.
    if state.geo_pick == GeoPick::Model {
        selected_model_pick(state).or_else(|| operation_feature_pick(state))
    } else {
        operation_feature_pick(state).or_else(|| selected_model_pick(state))
    }
}

fn selected_model_pick(state: &State) -> Option<(SrcRef, String)> {
    let world = &state.world;
    let name = state.selected_names().into_iter().find(|name| {
        model::find_by_name(world, name).is_some_and(|entity| {
            sketch::is_sketch(world, &entity)
                || (model::is_model(world, &entity) && !model::is_fixture(world, &entity))
        })
    })?;
    Some((SrcRef::Entity(name.clone()), name))
}

fn operation_feature_pick(state: &State) -> Option<(SrcRef, String)> {
    let world = &state.world;
    let UiTarget::Operation(name) = state.pane_target() else {
        return None;
    };
    let entity = model::find_by_name(world, &name)?;
    let SrcRef::Selection(picks) = model::operation_of(world, &entity)?.src else {
        return None;
    };
    let label = match picks.as_slice() {
        [] => return None,
        [pick] => camcraft_app::pick::geo_label(world, pick),
        _ => format!("{} picked features", picks.len()),
    };
    Some((SrcRef::Selection(picks), label))
}

/// The kit window's title of the save dialog (#5958).
pub(in crate::egui_app) const SAVE_TITLE: &str = "Save as Cut Recipe";
/// The kit window's title of the apply dialog (#5958).
pub(in crate::egui_app) const APPLY_TITLE: &str = "Apply Cut Recipe";
/// The body width in points; the kit sets the card width from it.
const WIDTH: f32 = 360.0;

pub(in crate::egui_app) fn window(ctx: &Context, state: &mut State) {
    // Operations > Apply Cut Recipe… (the kit menu) asks through the state.
    if std::mem::take(&mut state.cut_recipe_apply) {
        open_apply(ctx, state);
    }
    let Some(mut draft) =
        ctx.data_mut(|data| data.remove_temp::<Option<Dialog>>(draft_id()).flatten())
    else {
        state.cut_recipe_open = false;
        return;
    };
    let _span = crate::frame_cost::span("browser/cut_recipe_dialog");
    let id = crate::egui_app::panes::library_menu::window_id(crate::egui_app::panes::library_menu::Library::Recipes);
    // #6301: both windows keep their buttons in the kit footer (the kit
    // order: confirm, Cancel, left action); the title-row close or Escape
    // drops the draft. A typed name or a pending question is dropped by
    // the same close, and nothing is written.
    let (closed, answer) = match &mut draft {
        Dialog::Save(save) => {
            let valid = !save.name.trim().is_empty() || save.replace.is_some();
            kit_window::dialog(ctx, id, ("settings", SAVE_TITLE), WIDTH, ("Save", "Cancel", None), valid, |ui| draw_save(ui, save))
        }
        Dialog::Apply(apply) => {
            apply.pick = current_pick(state); // the pick of now (#9962: a reopened idle window is not for the old one)
            let footer = apply.footer();
            let valid = apply.footer_valid();
            kit_window::dialog(ctx, id, ("settings", APPLY_TITLE), WIDTH, footer, valid, |ui| draw_apply(ui, apply))
        }
    };
    let mut close = closed || matches!(draft, Dialog::Save(_)) && answer == Action::Cancel;
    match &mut draft {
        Dialog::Save(save) if !closed => {
            if answer == Action::Ok && save.replace.is_none() {
                close = save.submit(ctx, state);
            }
            close |= save.ask_replace(ctx, state);
        }
        Dialog::Apply(apply) if !closed => {
            close |= apply.answer(ctx, answer, state);
            apply.ask_delete(ctx, state);
        }
        _ => {}
    }
    state.cut_recipe_open = !close;
    if !close {
        ctx.data_mut(|data| data.insert_temp(draft_id(), Some(draft)));
    }
}

fn draw_save(ui: &mut Ui, draft: &mut SaveDraft) {
    let name = layout::text_row(ui, "Recipe name", &mut draft.name, "cut-recipe-name", 210.0);
    if std::mem::take(&mut draft.focus_name) {
        name.request_focus();
    }
    if let Some(error) = &draft.error {
        error_text::error_text(ui, ui.visuals().error_fg_color, error);
    }
}

impl SaveDraft {
    fn submit(&mut self, ctx: &Context, state: &mut State) -> bool {
        let result = (|| {
            let path = library_path(ctx)?;
            let recipe = match self.replace.as_deref() {
                Some(recipe) => recipe.clone(),
                None => state
                    .flush_page_of(&self.operation, "recipe not saved")
                    .and_then(|()| CutRecipe::capture(&state.world, &self.operation, &self.name))?,
            };
            match cut_recipe::add(&path, recipe.clone(), self.replace.is_some()) {
                Ok(()) => {
                    *state.status = format!("saved cut recipe '{}'", recipe.name);
                    Ok(true)
                }
                Err(LibraryError::Exists(_)) => {
                    self.replace = Some(Box::new(recipe));
                    Ok(false)
                }
                Err(err) => Err(err.to_string()),
            }
        })();
        match result {
            Ok(saved) => {
                self.error = None;
                saved
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    /// The Replace question (a kit prompt over the window, #6301). Only a
    /// click on "Replace <name>" writes; Enter, Escape and Cancel keep the
    /// stored recipe. Returns whether the window closes.
    fn ask_replace(&mut self, ctx: &Context, state: &mut State) -> bool {
        let Some(name) = self.replace.as_ref().map(|r| r.name.clone()) else {
            return false;
        };
        match prompts::replace(ctx, state, &name) {
            Some(Action::Ok) => {
                let saved = self.submit(ctx, state);
                if !saved {
                    self.replace = None;
                }
                saved
            }
            Some(_) => {
                self.replace = None;
                false
            }
            None => false,
        }
    }
}

impl ApplyDraft {
    fn selected_name(&self) -> Option<String> {
        let recipes = self.recipes.as_ref().ok()?;
        recipes.get(self.selected?).map(|r| r.name.clone())
    }

    /// The kit footer: renaming asks for the new name; otherwise the apply
    /// to the stock is the confirm and the apply to the pick the left action.
    fn footer(&self) -> (&'static str, &'static str, Option<&'static str>) {
        if self.rename.is_some() {
            ("Rename", "Cancel", None)
        } else {
            ("Apply to Stock", "Cancel", Some("Apply to Current Pick"))
        }
    }

    fn footer_valid(&self) -> bool {
        match &self.rename {
            Some((_, to)) => !to.trim().is_empty(),
            None => self.selected.is_some(),
        }
    }

    /// Reload the library after a rename or delete; a failed load shows its text.
    fn reload(&mut self, ctx: &Context) {
        self.recipes = library_path(ctx).and_then(|path| cut_recipe::load(&path).map_err(|e| e.to_string()));
        self.selected = None;
    }

    /// Run `edit` on the library file; its error text shows in the window.
    fn edit_library(&mut self, ctx: &Context, edit: impl FnOnce(&std::path::Path) -> Result<(), LibraryError>) -> bool {
        match library_path(ctx).and_then(|path| edit(&path).map_err(|e| e.to_string())) {
            Ok(()) => {
                self.error = None;
                self.reload(ctx);
                true
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    /// The footer answer of this frame. Returns whether the window closes.
    /// Cancel while renaming drops only the typed name.
    fn answer(&mut self, ctx: &Context, answer: Action, state: &mut State) -> bool {
        if self.delete.is_some() {
            return false;
        }
        if let Some((from, to)) = self.rename.clone() {
            match answer {
                Action::Ok => {
                    if self.edit_library(ctx, |path| cut_recipe::rename(path, &from, &to)) {
                        self.rename = None;
                    }
                }
                Action::Cancel => self.rename = None,
                _ => {}
            }
            return false;
        }
        let src = match answer {
            Action::Cancel => return true,
            Action::Ok => SrcRef::Stock,
            Action::Apply => match &self.pick {
                Some((src, _)) => src.clone(),
                None => return false,
            },
            _ => return false,
        };
        if let Ok(recipes) = &self.recipes
            && let Some(recipe) = self.selected.and_then(|index| recipes.get(index))
        {
            state.pending.push_back(CommandKind::ApplyCutRecipe { recipe: Box::new(recipe.clone()), src });
        }
        true
    }

    /// The Delete question (a kit prompt over the window, #6301): only a
    /// click on "Delete <name>" removes the recipe.
    fn ask_delete(&mut self, ctx: &Context, state: &State) {
        let Some(name) = self.delete.clone() else {
            return;
        };
        match prompts::delete(ctx, state, &name) {
            Some(Action::Ok) => {
                self.delete = None;
                self.edit_library(ctx, |path| cut_recipe::remove(path, &name));
            }
            Some(_) => self.delete = None,
            None => {}
        }
    }
}

fn draw_apply(ui: &mut Ui, draft: &mut ApplyDraft) {
    if let Some((from, to)) = &mut draft.rename {
        ui.label(format!("Rename '{from}'"));
        layout::text_row(ui, "New name", to, "cut-recipe-new-name", 210.0);
    } else {
        draw_list(ui, draft);
    }
    if let Some(error) = &draft.error {
        error_text::error_text(ui, ui.visuals().error_fg_color, error);
    }
}

fn draw_list(ui: &mut Ui, draft: &mut ApplyDraft) {
    match &draft.recipes {
        Ok(recipes) if recipes.is_empty() => {
            ui.label("The recipe library is empty: save a recipe first (right-click an operation in the Browser, then Save as Cut Recipe).");
        }
        Ok(recipes) => {
            ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                for (index, recipe) in recipes.iter().enumerate() {
                    if ui.selectable_label(draft.selected == Some(index), &recipe.name).clicked() {
                        draft.selected = Some(index);
                    }
                }
            });
        }
        Err(error) => {
            error_text::error_text(ui, ui.visuals().error_fg_color, error);
        }
    }
    let name = draft.selected_name();
    ui.horizontal(|ui| {
        if ui.add_enabled(name.is_some(), egui::Button::new("Rename…")).clicked()
            && let Some(name) = &name
        {
            draft.rename = Some((name.clone(), name.clone()));
        }
        if ui.add_enabled(name.is_some(), egui::Button::new("Delete…")).clicked() {
            draft.delete = name;
        }
    });
    match &draft.pick {
        Some((_, label)) => ui.label(format!("Current pick is {label}")),
        None => ui.label("Apply to Current Pick needs a pick: pick a model or operation geometry and reopen this list."),
    };
}
