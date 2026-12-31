//! The header of the Setup home: the setup's name and the "..." menu with the
//! commands of a setup. The same items open from its Browser row, with what the
//! rows under a setup had before: the adds at the end of the program, the
//! fixture commands, and the eyes of the stock and the work zero.
//! Provenance: our own page design; no vendor material.

use egui::{Align, Label, Layout, RichText, Ui};
use solidcraft_ui_kit::Item;

use camcraft_app::{model, setup};

use crate::state::{CommandKind, State, TreeMenuTarget};

use super::super::browser_menu;
use super::super::icons::{Icon, IconSet};
use super::super::layout::kit_button;
use super::super::panes::Cmd;
use super::super::theme::Tokens;

/// The accessible name and hover of the menu button.
pub(in crate::egui_app) const MENU_NAME: &str = "Setup actions";

const ACTIVATE: &str = "setup-activate";
const NEW: &str = "setup-new";
const NEW_HERE: &str = "setup-new-here";
const SHEETS: &str = "setup-sheets";
const DELETE: &str = "setup-delete";
const MACHINE: &str = "setup-machine";
const POST_PROCESS: &str = "setup-post-process";
const EYE_STOCK: &str = "setup-eye-stock";
const EYE_ZERO: &str = "setup-eye-zero";
const DELETE_ZERO: &str = "setup-delete-zero";
/// The submenus, and the start of the ids of their items.
const PROGRAM_MENU: &str = "program:";
const HOLDING_MENU: &str = "holding:";
const FURNITURE_MENU: &str = "furniture";
const STALE: &str = "setup-stale";
/// The commands of the whole program that the menu has too, with their ids.
/// They run each setup of the document, and their words say so.
const PROGRAM: [(&str, &str, Cmd); 3] = [
    ("program-all", "Regenerate the program", Cmd::RegenerateAll),
    ("program-simulate", "Simulate the program", Cmd::Simulate),
    ("program-post", "Post the program\u{2026}", Cmd::Post),
];

/// The setup context of a node's name (`""` - the implicit setup).
pub(in crate::egui_app) fn ctx_of(name: &str) -> Option<&str> {
    Some(name).filter(|n| !n.is_empty())
}

/// The items of another menu as a submenu; `prefix` keeps their ids apart.
fn submenu(state: &State, prefix: &str, label: &str, target: &TreeMenuTarget) -> Item {
    fn mark(prefix: &str, item: Item) -> Item {
        let children = item.children.into_iter().map(|c| mark(prefix, c)).collect();
        Item { id: format!("{prefix}{}", item.id), children, ..item }
    }
    // Its first row is a heading with the words of the submenu itself.
    let rows = browser_menu::items_of(state, target).into_iter().skip_while(Item::is_heading);
    Item::submenu(prefix, label, "", rows.map(|item| mark(prefix, item)).collect())
}

pub(super) fn header(ui: &mut Ui, state: &mut State, ctx: Option<&str>, pal: &Tokens) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // The button is drawn first, so the title takes the cut.
            let resp = kit_button(ui, true, true, "\u{b7}\u{b7}\u{b7}");
            resp.ctx.accesskit_node_builder(resp.id, |b| b.set_label(MENU_NAME));
            let resp = resp.on_hover_text(MENU_NAME);
            if let Some(item) = solidcraft_ui_kit::Menu::button_items(&resp, &items(state, ctx)) {
                pick(ui.ctx(), state, ctx, &item.id);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(tex) = IconSet::from_ctx(ui.ctx()).and_then(|set| set.texture(Icon::Setup).map(egui::TextureHandle::id)) {
                    ui.add(egui::Image::new((tex, egui::Vec2::splat(16.0))).tint(pal.text));
                }
                ui.add(Label::new(RichText::new(ctx.unwrap_or("Setup")).heading()).truncate());
                if ctx.is_some() {
                    // With a choice, the page says which setup it is.
                    let choice = setup::names(&state.world).len() > 1;
                    let active = choice && setup::active(&state.world).as_deref() == ctx;
                    ui.label(RichText::new(if active { "Active setup" } else { "Setup" }).color(pal.text_dim));
                }
            });
        });
    });
}

/// The eyes of the stock and the work zero, and the delete of the work zero
/// (the stock has its delete on the page).
fn furniture(state: &State, ctx: Option<&str>) -> Vec<Item> {
    let w = &state.world;
    let eye = |id: &str, what: &str, name: String, hidden: &[String]| {
        let verb = if hidden.contains(&name) { "Show" } else { "Hide" };
        Item::action(id, &format!("{verb} {what}"), "").on(model::find_by_name(w, &name).is_some())
    };
    vec![
        eye(EYE_STOCK, "stock", setup::stock_entity_name(w, ctx), &state.hidden_stocks),
        eye(EYE_ZERO, "work zero", setup::wcs_entity_name(w, ctx), &state.hidden_offsets),
        Item::sep(),
        Item { danger: true, ..Item::action(DELETE_ZERO, "Delete work zero", "") }.on(setup::wcs_entity(w, ctx).is_some()),
    ]
}

/// The commands of the setup `ctx`. A dark item says why on hover.
pub(in crate::egui_app) fn items(state: &State, ctx: Option<&str>) -> Vec<Item> {
    let active = setup::active(&state.world).as_deref() == ctx;
    let mut out = Vec::new();
    if !active {
        out.push(Item::action(ACTIVATE, "Make active", ""));
        out.push(Item::sep());
    }
    out.push(Item::action(NEW, "New setup", ""));
    out.push(Item::action(NEW_HERE, "New setup with this stock and work zero", ""));
    out.push(Item::sep());
    let stale = !crate::regenerate_actions::stale_of_setup(state, ctx).is_empty();
    out.push(Item::action(STALE, "Regenerate stale", "").off_because((!stale).then(|| "No stale operation in this setup".to_owned())));
    out.push(Item::sep());
    for (id, label, cmd) in PROGRAM {
        out.push(Item::action(id, label, "").on(super::super::panes::enabled(cmd, state)));
    }
    out.push(Item::action(SHEETS, "Export setup sheets\u{2026}", "").off_because(state.browser_refusal_of(&CommandKind::SetupSheetDialog).map(str::to_owned)));
    out.push(Item::sep());
    out.push(Item::action(MACHINE, "Machine\u{2026}", ""));
    out.push(Item::action(POST_PROCESS, "Post process\u{2026}", ""));
    out.push(submenu(state, PROGRAM_MENU, "Add to the program", &TreeMenuTarget::Operations));
    out.push(submenu(state, HOLDING_MENU, "Workholding", &TreeMenuTarget::Fixtures(ctx.unwrap_or_default().to_owned())));
    out.push(Item::submenu(FURNITURE_MENU, "Stock and work zero", "", furniture(state, ctx)));
    out.push(Item::sep());
    let why = match ctx {
        Some(name) => state.only_setup_refusal(name),
        None => Some("a document always has one setup".to_owned()),
    };
    out.push(Item { danger: true, ..Item::action(DELETE, "Delete setup", "") }.off_because(why));
    out
}

/// Run the picked item: each one is the command that the pages had before.
pub(in crate::egui_app) fn pick(egui: &egui::Context, state: &mut State, ctx: Option<&str>, id: &str) {
    let name = ctx.unwrap_or_default();
    // These two menus work on the active setup, so this one becomes active first.
    for (prefix, target) in [(PROGRAM_MENU, TreeMenuTarget::Operations), (HOLDING_MENU, TreeMenuTarget::Fixtures(name.to_owned()))] {
        if let Some(id) = id.strip_prefix(prefix) {
            super::super::browser_pane::focus(state, name);
            // The copy goes into this setup, not into the one it came from.
            if prefix == PROGRAM_MENU && id.parse() == Ok(super::super::tree_menu::MENU_PASTE) {
                return state.paste_operation_into(ctx);
            }
            return browser_menu::pick_of(egui, state, &target, id);
        }
    }
    match id {
        MACHINE => state.open_machines_window(name),
        POST_PROCESS => state.open_post_window(name),
        EYE_STOCK => {
            let stock = setup::stock_entity_name(&state.world, ctx);
            State::toggle_visibility(&mut state.hidden_stocks, &stock);
        }
        EYE_ZERO => {
            let zero = setup::wcs_entity_name(&state.world, ctx);
            State::toggle_visibility(&mut state.hidden_offsets, &zero);
        }
        DELETE_ZERO => {
            let zero = setup::wcs_entity_name(&state.world, ctx);
            state.queue(CommandKind::DeleteByName(zero));
        }
        ACTIVATE => state.pending.push_back(CommandKind::ActivateSetup(ctx.map(str::to_owned))),
        NEW => state.pending.push_back(CommandKind::AddSetup { carry: false }),
        NEW_HERE => {
            // The copy is of the active setup, so this one becomes active first: one command,
            // one undo step, and a refused copy changes nothing.
            state.pending.push_back(match ctx {
                Some(name) => CommandKind::AddSetupFrom(name.to_owned()),
                None => CommandKind::AddSetup { carry: true },
            });
        }
        STALE => crate::regenerate_actions::regenerate_stale_of_setup(state, ctx),
        SHEETS => state.pending.push_back(CommandKind::SetupSheetDialog),
        DELETE => state.pending.extend(ctx.map(|n| CommandKind::DeleteSetup(n.to_owned()))),
        _ => {
            if let Some((_, _, cmd)) = PROGRAM.into_iter().find(|(i, _, _)| *i == id) {
                super::super::panes::run_cmd(cmd, state);
            }
        }
    }
}
