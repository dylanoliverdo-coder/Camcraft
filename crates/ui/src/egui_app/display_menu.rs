//! The viewport's Display menu (#2818): the toolbar's Display button opens
//! it above the ribbon. Groups, top to bottom: Tools, the pill's own View
//! buttons (compact pill only), the display mode (a flyout), Look at (with
//! Measure, #6941), and View options (what the view shows, and the
//! projection, a flyout).
//! Each entry is view state: a direct field write, never a command. The
//! display mode and the grid switch are kept preferences (`state_view`).
//! #4493: the overlay line width and the anti-aliasing (#2958) moved to
//! the Settings window (`settings_window.rs`), and the group that held
//! them here is now "View options". #5534: the presets, the ground shadow
//! and the ambient occlusion (#2834) moved there too
//! (`settings_graphics.rs`): the menu keeps what a user changes while
//! working, so it fits a 1366 x 768 window without a scroll.
//!
//! Provenance: our own menu, written from the group list of issue #2818 and
//! published CAD viewport practice; our own wording. No vendor material.

use crate::state::{DisplayMode, State};
use crate::viewport::ProjectionMode;
use solidcraft_ui_kit::Item;

/// The group titles and the entry labels: the tests read the same words.
pub(crate) const GROUP_MODE: &str = "Display mode";
pub(crate) const GROUP_LOOK_AT: &str = "Look at";
pub(crate) const GROUP_VIEW: &str = "View options";
/// The groups of the buttons that the pill does not hold (#5497): the pill's
/// own buttons on a compact pill, and the tools always.
pub(crate) const GROUP_PILL: &str = "View buttons";
pub(crate) const GROUP_TOOLS: &str = "Tools";
pub(crate) const LOOK_AT_FACE: &str = "Look at a face";
pub(crate) const SHOW_GRID: &str = "Grid";
pub(crate) const SHOW_AXES: &str = "Origin axes";
pub(crate) const PERSPECTIVE: &str = "Perspective view";
pub(crate) const ORTHOGRAPHIC: &str = "Orthographic view";
pub(crate) const LOOK_AT_PLANE: &str = "Look at a work plane";
/// #6941: the flyout row that holds the two projection choices.
pub(crate) const GROUP_PROJECTION: &str = "Projection";
/// #9962: the flyout of the toolpaths and the machine (its picture, envelope and operator side).
pub(crate) const TOOLPATHS: &str = "All toolpaths";
pub(crate) const GROUP_SHOW: &str = "Show";
/// The rows of the flyout Show; the flyout names the verb, so the rows do not.
pub(crate) const ENVELOPE: &str = "Work envelope";
const NO_ENVELOPE: &str = "Mount a machine on the active setup to show its work envelope.";
const TOOLPATHS_ID: &str = "show-toolpaths";
const SHOW_ID: &str = "show";
const MACHINE_PICTURE_ID: &str = "show-machine";
const ENVELOPE_ID: &str = "show-envelope";
const SIDE_ID: &str = "show-operator-side";
/// #5176: the Measure entry (#6941: its own row, under "Look at").
pub(crate) const MEASURE: &str = "Measure features";

#[path = "measure_panel.rs"]
pub(crate) mod measure_panel;

/// The popup's id, and the flag that tells the kit when it was just opened.
const POPUP_ID: &str = "viewport-display-menu";

/// Draw the menu while it is open, on the kit's menu popup (#5959). `button`
/// is the Display button's rect: the menu stands above it (the kit opens on
/// the side with room), and a press on the button is the button's own, not
/// a "click elsewhere". The popup stays inside `pane`, and its rows scroll
/// when the pane is low (#4491).
pub(crate) fn draw(ui: &egui::Ui, state: &mut State, button: egui::Rect, pane: egui::Rect) {
    // #5176: the Measure readout floats over the view while the tool is armed.
    measure_panel::draw(ui, state, pane);
    use solidcraft_ui_kit::{Menu, MenuAnchor};
    let ctx = ui.ctx();
    let id = egui::Id::unique(POPUP_ID);
    let was_open = ctx.data(|d| d.get_temp::<bool>(id.with("open"))).unwrap_or(false);
    ctx.data_mut(|d| d.insert_temp(id.with("open"), state.display_menu_open));
    if !state.display_menu_open {
        Menu::dismiss(ctx, id);
        return;
    }
    let nav = super::viewport_toolbar::items(state);
    let compact = super::viewport_bar::is_compact_for(pane, nav.len());
    let rows = items(state, compact, &nav);
    let out = Menu::popup_with_bounds(ctx, id, MenuAnchor::Rect(button), &rows, !was_open, pane);
    if let Some(item) = out.picked {
        let away = pick(state, &item.id, &nav);
        if away || !item.keep_open {
            state.display_menu_open = false;
        }
    } else if out.close {
        state.display_menu_open = false;
    }
}

/// The rows of the menu, for the guards that read what the bottom bar draws.
#[cfg(test)]
pub(crate) fn rows_for_tests(state: &State, compact: bool) -> Vec<Item> {
    items(state, compact, &super::viewport_toolbar::items(state))
}

/// The menu as kit items: the groups in order, Tools first. A choice is a
/// radio row, a switch is a check row; both carry their state to AccessKit.
/// The rows that change view state keep the menu open.
fn items(state: &State, compact: bool, nav: &[super::viewport_bar::Nav]) -> Vec<Item> {
    let mut rows = vec![Item::heading(GROUP_TOOLS)];
    rows.extend(nav_items(state, "tools", &super::viewport_bar::MENU_TOOLS));
    rows.push(Item::sep());
    if compact {
        rows.push(Item::heading(GROUP_PILL));
        rows.extend(nav_items(state, "pill", nav));
        rows.push(Item::sep());
    }
    // One flyout instead of five radio rows: the menu keeps its height for
    // the Tools group at 1366 x 768. The current mode reads on the row.
    let modes = DisplayMode::ALL
        .iter()
        .map(|&mode| choice(&format!("{MODE_PREFIX}{}", mode.key()), mode.label(), mode == state.display, mode.tooltip()))
        .collect();
    rows.push(Item::submenu(MODE_ID, GROUP_MODE, "", modes).key(state.display.label()));
    rows.push(Item::sep());
    rows.push(Item::heading(GROUP_LOOK_AT));
    rows.push(armed(LOOK_AT_FACE, LOOK_AT_FACE, state.look_at_armed, "Click a face in the view. The view turns to face it."));
    rows.push(armed(
        LOOK_AT_PLANE_ID,
        LOOK_AT_PLANE,
        state.look_at_plane_armed,
        "Click an axis of an origin in the view. The view turns to face the plane of that axis. A click on Z gives the XY work plane.",
    ));
    // #6941: Measure has a labelled row of its own (it was a blank icon
    // button on the "Look at a face" row, #5176): the check shows it armed,
    // and the row names its key. The menu scrolls below Tools already.
    rows.push(
        armed(
            MEASURE_ID,
            MEASURE,
            crate::measure_pick::collecting(state),
            "Measure features: click faces, edges and points in the view and read their sizes and the distance between two. Changes nothing.",
        )
        .key(MEASURE_KEY),
    );
    rows.push(Item::sep());
    rows.push(Item::heading(GROUP_VIEW));
    // #9962: the toolpaths, and the machine with its envelope and operator side, are one flyout, as
    // the display mode and the projection are: one more row, which the menu has room for at
    // 1366 x 768 (two flat rows and a flyout made it scroll; a flyout of six rows scrolls too). The row stands first of the group: a flyout opens downward from its row and the pill is below, so
    // a row lower down leaves it room for two rows only.
    rows.push(Item::submenu(SHOW_ID, GROUP_SHOW, "", show_rows(state)));
    rows.push(switch(SHOW_GRID, SHOW_GRID, state.show_grid, "Show the ground grid below the model. The origin axes do not change it."));
    rows.push(switch(SHOW_AXES, SHOW_AXES, state.show_world_axes, "Show the axes of the world origin. The ground grid stays as it is."));
    // #6941: the projection pair is one flyout, as the display mode is, so
    // the Measure row costs the menu no height: every row still shows at
    // 1366 x 768. The current projection reads on the row.
    let persp = state.cam.projection == ProjectionMode::Perspective;
    let projections = vec![
        choice(PERSPECTIVE, PERSPECTIVE, persp, "Far objects look smaller, as the eye sees them."),
        choice(ORTHOGRAPHIC, ORTHOGRAPHIC, !persp, "Parallel edges stay parallel. Sizes do not change with distance."),
    ];
    let now = if persp { "Perspective" } else { "Orthographic" };
    rows.push(Item::submenu(PROJECTION_ID, GROUP_PROJECTION, "", projections).key(now));
    rows
}

/// #9962: the rows of the flyout Show. A machine row that cannot work now is off, is not checked
/// (nothing is drawn, so it does not say "on"), and says why on hover; the words are the ones that the Browser's drop-down had.
fn show_rows(state: &State) -> Vec<Item> {
    let mounted = crate::work_envelope::machine_mounted(state);
    let (can_picture, picture_tip) = crate::machine_view::switch(state);
    let envelope_tip = if mounted { crate::work_envelope::tooltip(state) } else { NO_ENVELOPE.to_owned() };
    let side_on = mounted && state.show_work_envelope;
    vec![
        Item {
            tip: Some(format!("All toolpaths: {}. Show or hide the path of every operation.", if state.show_all_paths { "on" } else { "off" })),
            ..switch(TOOLPATHS_ID, TOOLPATHS, state.show_all_paths, "")
        },
        switch(MACHINE_PICTURE_ID, crate::machine_view::LABEL, state.show_machine && can_picture, &picture_tip).off_because((!can_picture).then_some(picture_tip.clone())),
        switch(ENVELOPE_ID, ENVELOPE, state.show_work_envelope && mounted, &envelope_tip).off_because((!mounted).then(|| NO_ENVELOPE.to_owned())),
        switch(SIDE_ID, crate::operator_side::SWITCH, state.show_operator_side && side_on, crate::operator_side::TIP).off_because((!side_on).then(|| crate::operator_side::TIP_OFF.to_owned())),
    ]
}

const MODE_ID: &str = "display-mode";
const PROJECTION_ID: &str = "projection";
const MODE_PREFIX: &str = "display-mode:";
const NAV_PREFIX: &str = "nav:";
const LOOK_AT_PLANE_ID: &str = "look-at-plane";
/// #5176: the Measure row's id.
const MEASURE_ID: &str = "measure";
/// #6941: the Measure key, as the row and the command table show it.
pub(crate) const MEASURE_KEY: &str = "I";

fn base(id: &str, label: &str, tip: &str) -> Item {
    Item { tip: Some(tip.to_owned()), ..Item::action(id, label, "") }
}

/// A row of a choice: one radio of its group.
fn choice(id: &str, label: &str, on: bool, tip: &str) -> Item {
    Item { radio: true, checked: Some(on), keep_open: true, ..base(id, label, tip) }
}

/// A row of a switch: a check box.
fn switch(id: &str, label: &str, on: bool, tip: &str) -> Item {
    Item { checked: Some(on), keep_open: true, ..base(id, label, tip) }
}

/// A Look at row: checked while its pick is armed. Arming closes the menu.
fn armed(id: &str, label: &str, on: bool, tip: &str) -> Item {
    Item { checked: Some(on), keep_open: true, ..base(id, label, tip) }
}

/// One row for each button kind: the button's own accessible name, its
/// lit state as the check, and its own `act` (#5497). The id carries the
/// group, so Orbit, Pan and Zoom (in Tools and on a compact pill) stay unique.
fn nav_items(state: &State, group: &str, kinds: &[super::viewport_bar::Nav]) -> Vec<Item> {
    use super::viewport_bar::{is_active, label, tooltip};
    kinds
        .iter()
        .map(|&kind| {
            let id = format!("{NAV_PREFIX}{group}:{kind:?}");
            Item { checked: Some(is_active(state, kind)), keep_open: true, ..base(&id, label(kind), &tooltip(kind, state)) }
        })
        .collect()
}

/// What a picked row does: a direct write of view state, never a command.
/// The display mode and the grid are kept preferences (`persist_view`).
/// Returns true when the menu must close: the next click belongs to the
/// view (an armed Look at), or the Move / Rotate controls stand above the
/// pill, where the open menu would cover them.
fn pick(state: &mut State, id: &str, nav: &[super::viewport_bar::Nav]) -> bool {
    if let Some(key) = id.strip_prefix(MODE_PREFIX) {
        if let Some(&mode) = DisplayMode::ALL.iter().find(|m| m.key() == key)
            && state.display != mode
        {
            state.display = mode;
            state.persist_view();
        }
        return false;
    }
    if let Some(rest) = id.strip_prefix(NAV_PREFIX) {
        if let Some(kind) = nav_kind(rest, nav) {
            super::viewport_toolbar::press(state, kind);
            return matches!(kind, super::viewport_bar::Nav::Move | super::viewport_bar::Nav::Rotate);
        }
        return false;
    }
    match id {
        LOOK_AT_FACE => {
            crate::look_at::arm(state, !state.look_at_armed);
            return state.look_at_armed;
        }
        LOOK_AT_PLANE_ID => {
            crate::look_at_plane::arm(state, !state.look_at_plane_armed);
            return state.look_at_plane_armed;
        }
        MEASURE_ID => {
            return crate::measure_pick::toggle(state);
        }
        SHOW_GRID => {
            state.show_grid = !state.show_grid;
            state.persist_view();
        }
        SHOW_AXES => state.show_world_axes = !state.show_world_axes,
        // The one command of the bar's button and the search (it says why when it cannot).
        TOOLPATHS_ID => super::viewport_toolbar::press(state, super::viewport_bar::Nav::Paths),
        MACHINE_PICTURE_ID => state.show_machine = !state.show_machine,
        ENVELOPE_ID => state.show_work_envelope = !state.show_work_envelope,
        SIDE_ID => state.show_operator_side = !state.show_operator_side,
        PERSPECTIVE => state.cam.projection = ProjectionMode::Perspective,
        ORTHOGRAPHIC => state.cam.projection = ProjectionMode::Orthographic,
        _ => {}
    }
    false
}

/// The button kind of a nav row id (`group:Kind`, without the prefix).
fn nav_kind(rest: &str, nav: &[super::viewport_bar::Nav]) -> Option<super::viewport_bar::Nav> {
    let (group, name) = rest.split_once(':')?;
    let kinds: &[super::viewport_bar::Nav] = match group {
        "tools" => &super::viewport_bar::MENU_TOOLS,
        "pill" => nav,
        _ => return None,
    };
    kinds.iter().copied().find(|k| format!("{k:?}") == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #6019: in compact mode Tools and the pill share Orbit, Pan and Zoom;
    /// each row keeps its own id and every nav row resolves to its command.
    #[test]
    fn compact_menu_ids_are_unique_and_every_nav_row_resolves() {
        let state = State::default();
        let nav = super::super::viewport_toolbar::items(&state);
        let rows = items(&state, true, &nav);
        let mut seen = std::collections::HashSet::new();
        fn walk(rows: &[Item], seen: &mut std::collections::HashSet<String>) {
            for r in rows {
                if r.checked.is_some() || !r.children.is_empty() {
                    assert!(seen.insert(r.id.clone()), "duplicate id {}", r.id);
                }
                walk(&r.children, seen);
            }
        }
        walk(&rows, &mut seen);
        let navs: Vec<&String> = seen.iter().filter(|i| i.starts_with(NAV_PREFIX)).collect();
        assert_eq!(navs.len(), super::super::viewport_bar::MENU_TOOLS.len() + nav.len());
        for id in navs {
            let rest = id.strip_prefix(NAV_PREFIX).unwrap_or_default();
            assert!(nav_kind(rest, &nav).is_some(), "{id} resolves to a button kind");
        }
    }
}
