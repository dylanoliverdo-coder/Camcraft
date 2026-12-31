//! The Workholding group of the setup page: one item for each fixture that the
//! collision checks see (`fixture_rows`), one line of what they see when there is
//! none, and one button, "Add workholding", with the ways to add in its menu. The
//! machine table is a fact of the Machine group (`table_rows`): derived from the
//! machine file, never an entity. The page is layout only: every edit lands through
//! its command, and the adds only queue the dialog arms and `TagFixture`.
//!
//! Provenance: our own layout over the kit's button and menu, and our own commands;
//! no vendor material.

use egui::Ui;
use solidcraft_ui_kit::{Item, Menu};

use camcraft_app::{fixture, model, units};

use crate::state::{CommandKind, FixtureUi, State};

use super::layout::{note, prop_row};

/// The line of a setup that holds nothing yet, without and with a machine table.
pub(crate) const NONE_YET: &str = "No workholding: the collision checks see stock and part only.";
pub(crate) const TABLE_ONLY: &str = "No workholding: the collision checks see stock, part and the machine table.";
/// The button of the group, and its menu, the way most jobs are held first.
pub(crate) const ADD: &str = "Add workholding";
pub(crate) const ADDS: [&str; 7] =
    ["Add built-in vise…", "Add parallels…", "Add clamp…", "Add accessory…", "Import fixture…", "Add fixture plate…", "Add DXF / profile…"];
/// The place of the import in [`ADDS`].
const IMPORT: usize = 4;

/// The workholding section of the Setups and Fixtures pages (M3.2 stage
/// B): the solids the collision law sees in this context. `ctx` is the
/// setup, `None` for the document's implicit one.
pub(super) fn fixtures_section(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let mut fixtures = fixture::tagged(&state.world, ctx);
    // What holds the part first, then what stands in it or beside it.
    fixtures.sort_by_key(|(_, e)| !fixture::def_of(&state.world, e).is_some_and(|d| d.vise.is_some()));
    // A draft whose row vanished (deleted or untagged, here or via
    // undo) retires with it - the pane never edits a ghost.
    if !state.fixture_ui.name.is_empty() && !fixtures.iter().any(|(n, _)| n == &state.fixture_ui.name) {
        state.fixture_ui = FixtureUi::default();
    }
    state.retire_plate_place_drafts();
    state.retire_mod_vise_drafts();
    state.retire_accessory_size_drafts();
    state.retire_profile_edit_drafts();
    if fixtures.is_empty() {
        note(ui, if fixture::table_box(&state.world, ctx).is_some() { TABLE_ONLY } else { NONE_YET });
    }
    for (name, entity) in fixtures {
        let loc = model::transform_of(&state.world, &entity).unwrap_or_default();
        let fixed = fixture::def_of(&state.world, &entity).is_some_and(|d| d.fixed);
        // #8935: the row below takes this place when the fixture is deleted.
        let id = super::pages::page_id::named(state, &name);
        super::fields::owner::owned(ui, &id, &name, |ui| super::fixture_rows::row(ui, state, &name, &loc, fixed));
        ui.separator();
    }
    // What the jaws hold, just above the way to add more.
    super::vise_card::grip_line(ui, state, ctx);
    add_menu(ui, state, ctx);
}

/// The machine table, read from the machine file (in the Machine group).
pub(super) fn table_rows(ui: &mut Ui, state: &State, ctx: Option<&str>) {
    let Some(t) = fixture::table_box(&state.world, ctx) else { return };
    let u = state.units();
    let span = format!("{} \u{d7} {} {}", units::len(t.max.x - t.min.x, u, 1), units::len(t.max.y - t.min.y, u, 1), u.suffix());
    prop_row(ui, "Table", |ui| ui.label(span));
    prop_row(ui, "Table top", |ui| ui.label(format!("Z {} {}", units::len(t.max.z, u, 3), u.suffix())));
}

/// "Add workholding" and its menu. "Mark ... as fixture" joins only with exactly one
/// model selected, so it never guesses its target. The import is dark with its reason
/// in the browser build (#1431).
fn add_menu(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let setup = ctx.unwrap_or_default().to_owned();
    let import_off = state.browser_refusal_of(&CommandKind::ImportFixtureDialog).map(str::to_owned);
    let sel: Vec<String> = state
        .selected_names()
        .into_iter()
        .filter(|n| model::find_by_name(&state.world, n).is_some_and(|e| model::is_model(&state.world, &e)))
        .collect();
    let mut items: Vec<Item> = (0..).zip(ADDS).map(|(i, l)| Item::action(&i.to_string(), l, "").off_because(import_off.clone().filter(|_| i == IMPORT))).collect();
    if let [name] = sel.as_slice() {
        items.push(Item::sep());
        items.push(Item::action("mark", &format!("Mark {name} as fixture"), ""));
    }
    let r = super::fields::named(super::layout::kit_primary(ui, true, &format!("{ADD}\u{2026}")), ADD);
    let Some(picked) = Menu::button_items(&r, &items) else { return };
    state.pending.push_back(match picked.id.as_str() {
        // #788: a generic parametric vise, placed in one undoable step.
        "0" => CommandKind::BuiltinViseDialog(setup),
        // The dialog of the accessories, open on the kind that was chosen.
        "1" => CommandKind::AccessoryKindDialog(setup, "parallels"),
        "2" => CommandKind::AccessoryKindDialog(setup, "strap_clamp"),
        // #789: blocks, soft jaws, chucks and the rest.
        "3" => CommandKind::AccessoryDialog(setup),
        "4" => CommandKind::ImportFixtureDialog,
        // #819: a parametric grid plate, fixtures placed on its holes.
        "5" => CommandKind::FixturePlateDialog(setup),
        // #744: spun turning or extruded milling profile / DXF fixture.
        "6" => CommandKind::ProfileFixtureDialog(setup),
        _ => match sel.into_iter().next() {
            Some(name) => CommandKind::TagFixture { name, setup: ctx.map(str::to_owned) },
            None => return,
        },
    });
}
