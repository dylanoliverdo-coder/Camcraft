//! The Browser row menus on the kit (#5952): a secondary click, or Shift+F10
//! on a focused row, opens the kit's own menu (`NodeMenu::Items`) with the
//! row's verbs; the kit gives the arrows, Enter and Escape and the
//! accessible names. This file builds the items from the menu rows
//! (`tree_menu::lines`, `fixture_menu::menu_rows`) and runs the picked one
//! as the same undoable command as before. "Stop using as fixture" and a
//! retype are submenus with one confirming child, so Enter on a fresh menu
//! never answers a decision (the child cursor starts on Cancel). #7697: a
//! tool row has no menu any more - the tool library window deletes a tool -
//! so no target stands for a tool.
//! Provenance: our own mapping onto the public menu `Item` of the SolidCraft
//! UI kit (MIT OR Apache-2.0, the pinned rev); no HSMWorks material consulted.

use solidcraft_ui_kit::menu::Item;

use crate::state::{State, TreeMenuTarget};

use super::browser_tree::Leaf;
use super::{fixture_menu, setup_home, tree_menu};

/// The menu target of row `ix`, if the row has a menu.
pub(super) fn target_of(leaves: &[Leaf], ix: usize) -> Option<TreeMenuTarget> {
    match leaves.get(ix)? {
        Leaf::Op(name) => Some(TreeMenuTarget::Operation(name.clone())),
        Leaf::Entry(name) => Some(TreeMenuTarget::Entry(name.clone())),
        Leaf::Setup(name) => Some(TreeMenuTarget::Setup(name.clone())),
        Leaf::Model(name) => Some(TreeMenuTarget::Model { name: name.clone(), row: ix }),
        Leaf::ModelGroup(name) => Some(TreeMenuTarget::ModelGroup { name: name.clone(), row: ix }),
        _ => None,
    }
}

/// The id of a decision submenu's harmless first child: it closes the menu
/// and queues nothing.
pub(super) const CANCEL: &str = "cancel";

/// A decision's item: a submenu whose first child is "Cancel" (the kit's
/// child cursor starts there) and whose second child runs the command.
pub(super) fn decision_item(id: &str, text: &str, confirm: &str, on: bool, why: Option<String>) -> Item {
    let cancel = Item::action(CANCEL, "Cancel", "");
    let child = Item::action(id, confirm, "").on(on).off_because(why.clone());
    Item { enabled: on, tip: why, ..Item::submenu(&format!("ask:{id}"), text, "", vec![cancel, child]) }
}

/// The kit items of row `ix`'s menu (built only while the menu is open).
pub(super) fn items(state: &State, leaves: &[Leaf], ix: usize) -> Vec<Item> {
    target_of(leaves, ix).map_or_else(Vec::new, |target| items_of(state, &target))
}

/// The items of `target`. A setup's menu has the ones of its program and of
/// its workholding as submenus (`setup_home::menu`).
pub(super) fn items_of(state: &State, target: &TreeMenuTarget) -> Vec<Item> {
    match target {
        TreeMenuTarget::Setup(name) => setup_home::menu::items(state, setup_home::menu::ctx_of(name)),
        TreeMenuTarget::Operation(name) => tree_menu::op_items(state, name),
        TreeMenuTarget::Operations | TreeMenuTarget::Entry(_) => tree_menu::lines(state, target)
            .into_iter()
            .map(|line| match line.code {
                None => Item::heading(&line.text),
                Some(code) => Item::action(&code.to_string(), &line.text, "").on(line.on),
            })
            .collect(),
        _ => fixture_menu::menu_rows(state, target)
            .into_iter()
            .enumerate()
            .map(|(k, (text, cmd))| {
                let Some(cmd) = cmd else { return Item::heading(&text) };
                let why = fixture_menu::refused(state, &cmd).map(str::to_owned);
                if let Some(confirm) = fixture_menu::decision(target, &cmd) {
                    let on = why.is_none();
                    return decision_item(&k.to_string(), &text, &confirm, on, why);
                }
                Item::action(&k.to_string(), &text, "").off_because(why)
            })
            .collect(),
    }
}

/// Run the picked item `id` of row `ix`'s menu.
pub(super) fn pick(ctx: &egui::Context, state: &mut State, leaves: &[Leaf], ix: usize, id: &str) {
    let Some(target) = target_of(leaves, ix) else { return };
    pick_of(ctx, state, &target, id);
    state.tree_menu = None;
}

/// Run the item `id` of `target`'s menu.
pub(super) fn pick_of(ctx: &egui::Context, state: &mut State, target: &TreeMenuTarget, id: &str) {
    match target {
        TreeMenuTarget::Setup(name) => setup_home::menu::pick(ctx, state, setup_home::menu::ctx_of(name), id),
        TreeMenuTarget::Operation(_) | TreeMenuTarget::Operations | TreeMenuTarget::Entry(_) => {
            if let Ok(code) = id.parse::<usize>() {
                tree_menu::act(ctx, state, target, code);
            }
        }
        _ => fixture_menu::pick(state, target, id),
    }
}
