//! The Stock page's Profiles group (#1863, #2679): add a profile from DXF
//! or typed text, and edit one row per profile placed on the active setup's stock with
//! its placement (X, Y on the stock top and a turn about its normal),
//! Hide / Show and Delete. A placement edit is a draft until "Place
//! profile" queues one `MoveSketch`; Delete queues one `DeleteEntity`.
//! Hide / Show is view state, like the browser eye.
//!
//! Provenance: our own page over this repo's #1862 commands, from the
//! maintainer's words on issue 1863; no vendor material consulted.

use egui::{RichText, Ui};

use camcraft_app::{model, setup, sketch};

use crate::state::{CommandKind, State};

use super::fields::{num, num_plain, numeric};
use super::layout::{named_by, note, prop_grid};

/// The door's label (also what the structural tests read).
pub(crate) const ADD_LABEL: &str = "Add DXF profile…";

pub(super) fn profiles_group(ui: &mut Ui, state: &mut State) {
    let active = setup::active(&state.world);
    let disabled_help = match sketch::stock_face(&state.world, active.as_deref()) {
        Ok(Some(_)) => None,
        Ok(None) => Some("Make a stock first to place text on its top face."),
        Err(why) => Some(why),
    };
    ui.horizontal_wrapped(|ui| {
        let add = ui
            .add_enabled(disabled_help.is_none(), egui::Button::new(ADD_LABEL))
            .on_hover_text("Place a DXF drawing on the top of this stock, as a profile for 2D, plasma and wire EDM operations")
            .on_disabled_hover_text("make a stock first - a DXF profile is placed on the stock top");
        if add.clicked() {
            state.pending.push_back(CommandKind::AddDxfProfileDialog);
        }
        super::stock_text::text_button(ui, state, disabled_help);
    });
    super::stock_text::text_form(ui, state, disabled_help);
    let names = sketch::placed_in(&state.world, active.as_deref());
    if names.is_empty() {
        note(ui, "No profiles on this stock.");
        return;
    }
    for name in names {
        profile_row(ui, state, &name);
    }
}

fn profile_row(ui: &mut Ui, state: &mut State, name: &str) {
    let u = state.units();
    let Some((entity, profile)) = sketch::find(&state.world, name) else {
        return;
    };
    let placed = model::transform_of(&state.world, &entity)
        .and_then(sketch::face_placement)
        .map_or([0.0; 3], |(x, y, a)| [x, y, a]);
    let mut draft = state.sketch_ui.drafts.get(name).copied().unwrap_or(placed);
    ui.separator();
    ui.label(RichText::new(name).strong());
    if let Some(warning) = crate::off_stock_memo::off_stock_warning(&state.world, u, name) {
        ui.colored_label(super::colorvision::text_inks(ui, &state.session_prefs).warn, warning);
    }
    if let Some(recipe) = profile.recipe {
        super::stock_quick_op::recipe_fields(ui, state, name, entity.0, recipe);
    }
    prop_grid(ui, &format!("stock_profile_grid_{name}"), |ui| {
        let x = ui.label("Profile X");
        named_by(ui, x.id, |ui| num(ui, u, &mut draft[0]));
        ui.end_row();
        let y = ui.label("Profile Y");
        named_by(ui, y.id, |ui| num(ui, u, &mut draft[1]));
        ui.end_row();
        let a = ui.label("Profile angle (deg)");
        named_by(ui, a.id, |ui| num_plain(ui, &mut draft[2]));
        ui.end_row();
    });
    if draft == placed {
        state.sketch_ui.drafts.remove(name);
    } else {
        state.sketch_ui.drafts.insert(name.to_owned(), draft);
    }
    let hidden = state.hidden_models.iter().any(|n| n == name);
    ui.horizontal(|ui| {
        if ui.add_enabled(draft != placed || numeric::editing(ui), egui::Button::new("Place profile")).clicked() {
            let [x, y, angle_deg] = draft;
            state.pending.push_back(CommandKind::MoveSketch { name: name.to_owned(), x, y, angle_deg });
        }
        if ui.button(if hidden { "Show profile" } else { "Hide profile" }).clicked() {
            State::toggle_visibility(&mut state.hidden_models, name);
        }
        if ui.button("Delete profile").clicked() {
            state.pending.push_back(CommandKind::DeleteByName(name.to_owned()));
        }
    });
    // #4476: this profile's circles as the hole pattern's points.
    let fill = ui
        .button("Use circle centres")
        .on_hover_text("Fill the Hole pattern form with the centres and the diameter of this profile's circles");
    if fill.clicked() {
        super::stock_quick_op::hole_pattern_run::fill_from_sketch(ui.ctx(), state, name);
    }
    chain_edit(ui, state, name, &profile);
}

/// The most chain rows one profile row lists (a big drawing stays usable).
const MAX_CHAIN_ROWS: usize = 100;

/// #5049: tick chains, name a layer and "Move chains to layer", or
/// "Split into parts": each button queues one undoable command; a
/// refusal shows as the page's setup error.
fn chain_edit(ui: &mut Ui, state: &mut State, name: &str, profile: &camcraft_app::schema::Sketch) {
    let chains = profile.data.chains();
    let rows: Vec<_> = chains.all().take(MAX_CHAIN_ROWS).map(|c| (c.id(), c.is_closed(), c.layer().to_owned())).collect();
    let total = chains.closed.len() + chains.open.len();
    if total > rows.len() {
        ui.label(RichText::new(format!("{name}: first {} of {total} chains listed", rows.len())).weak());
    }
    let mut picks = state.sketch_ui.chain_picks.get(name).cloned().unwrap_or_default();
    for (i, (id, closed, layer)) in rows.iter().enumerate() {
        let mut on = picks.contains(id);
        let label = format!("{name} chain {} · {} · {layer}", i + 1, if *closed { "closed" } else { "open" });
        if ui.checkbox(&mut on, label).changed() {
            if on {
                picks.insert(*id);
            } else {
                picks.remove(id);
            }
        }
    }
    if picks.is_empty() {
        state.sketch_ui.chain_picks.remove(name);
    } else {
        state.sketch_ui.chain_picks.insert(name.to_owned(), picks.clone());
    }
    let mut layer = state.sketch_ui.layer_drafts.get(name).cloned().unwrap_or_default();
    prop_grid(ui, &format!("stock_profile_layer_grid_{name}"), |ui| {
        let l = ui.label("Target layer");
        ui.add(egui::TextEdit::singleline(&mut layer)).labelled_by(l.id);
        ui.end_row();
    });
    state.sketch_ui.layer_drafts.insert(name.to_owned(), layer.clone());
    ui.horizontal(|ui| {
        if ui.button("Move chains to layer").clicked() {
            let chains = picks.iter().copied().collect();
            state.pending.push_back(CommandKind::MoveChainsToLayer { name: name.to_owned(), chains, layer: layer.clone() });
        }
        if ui.button("Split into parts").clicked() {
            state.pending.push_back(CommandKind::SplitSketch { name: name.to_owned() });
        }
    });
}
