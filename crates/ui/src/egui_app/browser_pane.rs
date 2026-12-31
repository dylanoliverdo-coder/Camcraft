//! The browser pane (#343, split from `panes`): the header with Expand all and
//! Collapse all, then the tree, drawn by the SolidCraft kit's Browser (#5952,
//! `browser_kit`), with its click law here. A setup node's radio queues
//! `ActivateSetup`, and so do the rows of its stock, work zero, tools and
//! fixtures: their groups of the page edit the active setup. The row of the
//! setup itself, of an operation and of an entry activate nothing.
//! Provenance: our own port of the imgui browser (our code) and the
//! maintainer's per-node behaviour (#343); no HSMWorks material consulted.

use std::collections::HashMap;

use egui::Ui;

use camcraft_app::{model, setup};

use crate::state::{CommandKind, SetupPage, State, UiTarget};

use super::browser_kit::{self, Act};
use super::browser_tree::{Leaf, browser_rows};
use super::icons::IconSet;
use super::layout::shelf_popup;
use super::theme::{Tokens, clamp};

#[path = "cut_recipe_dialog.rs"]
pub(super) mod cut_recipe_dialog;

/// The browser pane.
pub fn browser(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    shelf_popup::sync(ui.ctx(), state);
    // One compact chrome row: the two whole-tree gestures. The tree starts right under it.
    egui::Frame::NONE
        .fill(pal.strip_fill())
        .inner_margin(egui::Margin::symmetric(
            clamp::range(pal.tree_pad_x, clamp::SPACING).round() as i8,
            clamp::range(pal.tree_pad_y, clamp::SPACING).round() as i8,
        ))
        .show(ui, |ui| {
            // Wrap the chrome at the visible pane edge so the tree below
            // keeps its trailing eyes and actions inside the pane.
            fit_to_pane(ui);
            ui.horizontal_wrapped(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                // #6302: Expand all and Collapse all stay on one row at the default pane
                // width: a small gap. (#9962: the View drop-down is gone: what changes the 3D
                // view is in the bottom bar of the view.)
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().button_padding.x = 3.0;
                if solidcraft_ui_kit::button(ui, "Expand all", solidcraft_ui_kit::Button::Normal)
                    .on_hover_text("Open each setup and the models")
                    .clicked()
                {
                    state.set_browser_open(true);
                }
                if solidcraft_ui_kit::button(ui, "Collapse all", solidcraft_ui_kit::Button::Normal)
                    .on_hover_text("Fold each setup and the models")
                    .clicked()
                {
                    state.set_browser_open(false);
                }
            });
        });
    ui.add_space(2.0);
    ui.scope(|ui| {
        fit_to_pane(ui);
        tree(ui, state, pal, icons);
    });
}

fn fit_to_pane(ui: &mut Ui) {
    let room = (ui.clip_rect().right() - ui.cursor().left()).min(ui.available_width()).max(0.0);
    ui.set_max_width(room);
}

fn tree(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    let (rows, leaves) = browser_rows(state);
    let setups = op_setups(state, &leaves);
    // The kit's menus read the state while the kit holds the Browser's own
    // gesture state: take that out for the pass and put it back.
    let mut kit = std::mem::take(&mut state.browser);
    let (drawn, acts) = browser_kit::show_with_menus(ui, &mut kit, &rows, &leaves, &setups, icons, &|ix| super::browser_menu::items(state, &leaves, ix));
    state.browser = kit;
    let rename_row = super::model_group_menu::tree_rename(ui, state, &drawn, &leaves);
    for act in acts {
        // The row under the name field takes no click of its own.
        if !matches!(act, Act::Click(ix) if Some(ix) == rename_row) {
            run(ui.ctx(), state, &leaves, act);
        }
    }
    super::model_group_menu::tree_picker(ui, state, pal, &drawn, &leaves);
}

/// The setup of each operation and entry row: a drag lands only within it.
fn op_setups(state: &State, leaves: &[Leaf]) -> HashMap<usize, Option<String>> {
    leaves
        .iter()
        .enumerate()
        .filter_map(|(ix, leaf)| match leaf {
            Leaf::Op(name) | Leaf::Entry(name) => Some((
                ix,
                model::find_by_name(&state.world, name)
                    .and_then(|e| camcraft_app::program_entry::effective_setup(&state.world, &e)),
            )),
            _ => None,
        })
        .collect()
}

/// Run one of the kit's events as CamCraft's command.
fn run(ctx: &egui::Context, state: &mut State, leaves: &[Leaf], act: Act) {
    let leaf = |ix: usize| leaves.get(ix).cloned();
    match act {
        Act::Click(ix) => {
            if let Some(leaf) = leaf(ix) {
                click(state, leaf);
            }
        }
        Act::Eye(ix) => {
            if let Some(leaf) = leaf(ix) {
                eye(state, &leaf);
            }
        }
        Act::Activate(ix) => {
            if let Some(Leaf::Setup(name)) = leaf(ix) {
                focus(state, &name);
            }
        }
        Act::Fold(ix, open) => match leaf(ix) {
            Some(Leaf::Parent(section)) => state.set_section_open(section, open),
            Some(Leaf::Setup(name)) => state.set_setup_open(&name, open),
            Some(Leaf::ModelGroup(key)) => state.set_model_group_expanded(&key, open),
            _ => {}
        },
        // The kit draws the menu (`browser_menu`): note its target.
        Act::Menu(ix) => state.tree_menu = super::browser_menu::target_of(leaves, ix),
        Act::MenuItem(ix, id) => super::browser_menu::pick(ctx, state, leaves, ix, &id),
        Act::Move { source, target, after } => {
            if let (Some(Leaf::Op(name) | Leaf::Entry(name)), Some(Leaf::Op(to) | Leaf::Entry(to))) = (leaf(source), leaf(target)) {
                state.pending.push_back(CommandKind::ReorderOperation { name, target: to, after });
            }
        }
        Act::Rename(ix) => match leaf(ix) {
            Some(Leaf::ModelGroup(key)) => state.begin_model_group_rename(&key),
            Some(Leaf::Op(name)) => super::tree_menu::rename(state, &name),
            _ => {}
        },
        // #5887: opens the Issues card at the row of its operation (and
        // selects the operation, as a click on the row does).
        // #6955: stops the generation of that operation (the Jobs tab's rule).
        Act::CancelGeneration(ix) => {
            if let Some(Leaf::Op(name)) = leaf(ix) {
                state.cancel_generation_of(&name);
            }
        }
        Act::ShowIssues(ix) => {
            if let Some(Leaf::Op(name)) = leaf(ix) {
                click(state, Leaf::Op(name.clone()));
                state.issues_view.ask(&name);
            }
        }
    }
}

/// Make `setup` the active setup unless it already is, or it is the
/// implicit setup of a setup-free document.
pub(super) fn focus(state: &mut State, name: &str) {
    if name.is_empty() || setup::active(&state.world).as_deref() == Some(name) {
        return;
    }
    state.pending.push_back(CommandKind::ActivateSetup(Some(name.to_owned())));
}

pub(super) fn eye(state: &mut State, leaf: &Leaf) {
    match leaf {
        Leaf::Model(n) | Leaf::Sketch(_, n) => State::toggle_visibility(&mut state.hidden_models, n),
        Leaf::ModelGroup(key) => state.toggle_model_group_visibility(key),
        Leaf::Op(n) => State::toggle_visibility(&mut state.hidden_paths, n),
        Leaf::Setup(n) => state.toggle_setup_display(n),
        _ => {}
    }
}

/// Open the Stock group of `setup`'s page with its block selected.
pub(super) fn open_stock(state: &mut State, setup: &str) {
    state.show_in(setup, UiTarget::Stock);
}

/// A click on a row: `State::show` sets the page, the mark and what Delete acts on.
pub(super) fn click(state: &mut State, leaf: Leaf) {
    match leaf {
        // A section header folds through the kit (`click_folds`).
        Leaf::Section | Leaf::Parent(_) => {}
        // A look, as before: the page says that the setup is not the active one.
        Leaf::Setup(name) => state.show(UiTarget::SetupNode(name, SetupPage::Settings)),
        Leaf::Model(n) => state.show(UiTarget::Model(n)),
        Leaf::ModelGroup(key) => state.show(UiTarget::ModelGroup(key)),
        // #1863: a profile opens its Stock page (its placement lives
        // there) and is selected, so Del deletes it (undoable).
        Leaf::Sketch(s, n) => state.show_profile(&s, &n),
        Leaf::Op(n) => state.show(UiTarget::Operation(n)),
        // #155: selected, so Del deletes it (undoable); no page of its own.
        Leaf::Entry(n) => state.show_entry(&n),
        // D2 fallback: a setup's row opens the matching group of its page.
        Leaf::Prop(setup, p) => state.show_in(&setup, p.target(&setup)),
        Leaf::Tool(_, n) => super::tool_library_dialog::leave::open_tool(state, &n),
    }
}
