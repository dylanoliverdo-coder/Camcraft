//! The application bar with File only (#7030): each command
//! that the menus Edit, View, Operations, Window and Help list has another way in,
//! so none is lost when the menus are out of the bar.
//! Gate map: covers ui::egui_app::panes, ui::egui_app::panel_setups.
//! Provenance: our own tests over our own shell; no vendor material.

use egui::accesskit::Role;

use super::*;
use crate::egui_app::layout::{self, ViewRow};
use crate::state::Panel;

type H = Harness<'static, ShellUi>;

/// The seeded shell.
fn file_only() -> H {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

fn button(h: &H, label: &str) -> bool {
    h.query_by_role_and_label(Role::Button, label).is_some()
}

/// The command search finds each row of the command table and each operation kind by
/// its name, also a multi-axis kind that the row leaves out.
#[test]
fn the_search_finds_each_command_of_the_old_menus() {
    let h = file_only();
    let st = &h.state().state;
    let mut lost = Vec::new();
    let mut saw_multi_axis = false;
    let removed_menus: Vec<String> = panes::Menu::ALL
        .into_iter()
        .filter(|m| *m != panes::Menu::File)
        .map(|m| format!("{} ›", m.title()))
        .collect();
    let old = panes::TABLE.iter().filter(|r| r.menu.is_some_and(|m| m != panes::Menu::File));
    // The menu Operations lists the kinds of the active setup's machine.
    let kinds = camcraft_app::operation::KindInfo::ALL.iter().enumerate().filter(|(_, k)| k.admits(camcraft_app::machine::Kind::Mill)).map(|(i, k)| (k.label, Cmd::Create(i)));
    for (name, cmd) in old.map(|r| (r.label, r.cmd)).chain(kinds) {
        let found = panes::search_hits(st, name).into_iter().find(|x| x.field.is_none() && x.cmd == cmd);
        match found {
            Some(hit) => {
                assert!(
                    removed_menus.iter().all(|prefix| !hit.path.starts_with(prefix)),
                    "{name}: a path to a menu that is not there: {}",
                    hit.path
                );
                if hit.path == "Multi-axis" {
                    saw_multi_axis = true;
                }
            }
            None => lost.push(name),
        }
    }
    assert!(saw_multi_axis, "a multi-axis kind on a 3-axis machine shows its section name without a menu prefix");
    assert!(lost.is_empty(), "no way in without the menus: {lost:?}");
}

/// "Panels" in the command search opens the View menu: a check row for each card and for
/// the ribbon; a click switches the card, and the Ribbon row folds and opens the ribbon.
#[test]
fn the_search_opens_the_view_menu_with_the_switches() {
    let mut h = file_only();
    // By the keys: S, the words, Enter (the Enter must not press a row of the menu it opens).
    super::view_menu::search_keys::search_by_keys(&mut h, "Panels");
    for row in layout::ROWS.into_iter().filter(|r| matches!(r, ViewRow::Panel(_))) {
        assert!(h.query_by_role_and_label(Role::CheckBox, layout::row_label(row)).is_some(), "{}", layout::row_label(row));
    }
    let open = h.state().state.panels_open.get(Panel::AiChat);
    h.get_by_role_and_label(Role::CheckBox, "AI Chat").click();
    h.run_steps(4);
    assert_ne!(h.state().state.panels_open.get(Panel::AiChat), open, "the row switches the panel");
    for folded in [true, false] {
        super::view_menu::pick(&mut h, panes::RIBBON);
        assert_eq!(h.state().state.ribbon_view.folded, folded, "the row folds the ribbon and opens it");
    }
}

/// View > Theme is in Settings, and Help is the Help button.
#[test]
fn the_theme_is_in_settings_and_help_has_its_button() {
    let mut h = file_only();
    let st = &h.state().state;
    let all: Vec<String> = st.theme_options().into_iter().map(|(label, _)| label).collect();
    for (label, _) in st.theme_door_options() {
        assert!(all.contains(&label), "{label} is not in the list of Settings");
    }
    crate::egui_app::settings_window::open_at(&mut h.state_mut().state, crate::egui_app::settings_window::Section::Appearance);
    h.run_steps(4);
    h.get_by_role_and_label(Role::ComboBox, crate::egui_app::settings_window::COLOR_VISION).click();
    h.run_steps(4);
    for mode in camcraft_app::schema::ColorVision::ALL {
        assert!(h.query_all_by_label(mode.label()).next().is_some(), "{} is in Settings", mode.label());
    }
    let mut h = file_only();
    h.get_by_role_and_label(Role::Button, panes::HELP).click();
    h.run_steps(3);
    for row in ["Tips", "Keyboard shortcuts", "User guide", panes::ABOUT] {
        assert!(button(&h, row), "{row} is under the Help button");
    }
}

/// Commands whose place is a control that the table does not list. Each
/// row says where; the test below reads the other places from the code.
const OTHER_PLACES: &[(Cmd, &str)] = &[
    (Cmd::Settings, "the gear at the right end of the bar"),
    (Cmd::Theme, "Settings > Appearance"),
    (Cmd::Measure, "the Display menu of the viewport bar"),
    (Cmd::Nav(crate::egui_app::viewport_bar::Nav::Back), "the compass of the view: the tip of Y, or a second click on the tip of -Y (`tests/compass.rs`)"),
    (Cmd::Nav(crate::egui_app::viewport_bar::Nav::Left), "the compass of the view: the tip of -X, or a second click on the tip of X (`tests/compass.rs`)"),
    (Cmd::Nav(crate::egui_app::viewport_bar::Nav::Bottom), "the compass of the view: the tip of -Z, or a second click on the tip of Z (`tests/compass.rs`)"),
    (Cmd::Projection, "the Projection flyout of the Display menu of the viewport bar"),
    (Cmd::Nav(crate::egui_app::viewport_bar::Nav::Wire), "the Display mode flyout of the Display menu of the viewport bar"),
    (Cmd::Copy, "the context menu of an operation in the Browser"),
    (Cmd::Paste, "the context menu of an operation in the Browser"),
    (Cmd::Delete, "the context menu of an operation in the Browser"),
    (Cmd::ApplyCutRecipe, "the Operations row of the Browser"),
    (Cmd::Stock, "the Stock row of the setup in the Browser"),
    (Cmd::Origin, "the Work zero row of the setup in the Browser"),
];

/// Commands that only the command search and a key reach, each with its
/// reason (#9758). A command goes here only on purpose.
const SEARCH_ONLY: &[(Cmd, &str)] = &[];

/// #9758: each command of the table has a visible place, read from the live surfaces: the
/// buttons and the menus of the ribbon groups (`left_groups`, `run_group`), the File menu, the
/// quick actions, the menus of the bar (`app_bar_view::MENUS`: View is Cmd::View), the Display menu (its row Toolpaths), the DEFAULT buttons of the viewport bar (not its catalogue: a button that a person
/// may add is no place that is drawn; that is why Paths, in the catalogue only, was counted
/// as visible while only the search and the Browser's drop-down reached it), and the controls of `OTHER_PLACES`; or it stands in `SEARCH_ONLY` with a
/// reason. A command that loses its last place turns this test red, also View out of the bar and
/// one ribbon command dropped. The rule of the UI owner (29 Dec): a ribbon button is an action;
/// what opens a place or changes the window stands in the Browser, the View menu or Settings
/// (`docs/ui/design.md`, the ribbon).
#[test]
fn each_command_has_a_visible_place_or_stands_in_the_search_only_list() {
    let h = file_only();
    use camcraft_app::machine::Kind;
    use crate::egui_app::viewport_toolbar::{DEFAULT, cmd_of};
    let mut visible: Vec<Cmd> = Vec::new();
    for kind in [Kind::Mill, Kind::Lathe, Kind::WireEdm] {
        for setups in [0, 1, 3] {
            let facts = panes::RowFacts { families: crate::ribbon_tabs::families(kind, false, &[]), setup: None, setups };
            for g in panes::left_groups(&facts, &[]).into_iter().chain([panes::run_group()]) {
                visible.extend(g.cells);
                visible.extend(g.menu);
            }
        }
    }
    visible.extend(panes::TABLE.iter().filter(|r| r.menu == Some(panes::Menu::File)).map(|r| r.cmd));
    visible.extend(panes::QUICK.iter().map(|q| q.cmd));
    let keys = panes::menu_keys();
    if keys.contains(&"view") {
        visible.push(Cmd::View);
    }
    // The Library menu has Tools… (#9761).
    if keys.contains(&"library") {
        visible.push(Cmd::Tools);
    }
    visible.extend(DEFAULT.iter().filter_map(|n| cmd_of(*n)));
    // The Display menu of the bar has the row Toolpaths.
    let menu = crate::egui_app::display_menu::rows_for_tests(&h.state().state, false);
    if menu.iter().any(|i| i.label == crate::egui_app::display_menu::TOOLPATHS) {
        visible.push(Cmd::Paths);
    }
    visible.extend(OTHER_PLACES.iter().map(|(c, _)| *c));
    let mut wrong = Vec::new();
    for r in panes::TABLE {
        let listed = SEARCH_ONLY.iter().any(|(c, why)| *c == r.cmd && !why.is_empty());
        if !visible.contains(&r.cmd) && !listed {
            wrong.push(format!("{} has no visible place and is not in the search-only list", r.label));
        }
        if listed && visible.contains(&r.cmd) {
            wrong.push(format!("{} is in the search-only list but has a visible place", r.label));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// #7698: each button of the ribbon is an action (the rule of the UI owner, 29 Dec):
/// no button only opens a place or changes the window. Setup adds a setup; the
/// operation kinds, Generate, Simulate and Post act on the job.
#[test]
fn each_button_of_the_ribbon_is_an_action() {
    use camcraft_app::machine::Kind;
    for kind in [Kind::Mill, Kind::Lathe, Kind::WireEdm] {
        let h = super::ribbon_kit_row::shell_on(1366.0, 768.0, kind);
        let row = super::ribbon_kit_row::drawn(&h);
        assert!(!row.cells.is_empty());
        for cell in &row.cells {
            let cmd = cell.cmd;
            let action = matches!(cmd, Cmd::Setups | Cmd::Create(_) | Cmd::More(_) | Cmd::Run | Cmd::Simulate | Cmd::Post);
            assert!(action, "{cmd:?} on {kind:?} only opens a place or changes the window: it does not belong in the ribbon");
        }
    }
}

/// The guard above lists the Stock and Work zero rows of the Browser as places: they must be
/// drawn there (a row that is named and not drawn is no place).
#[test]
fn the_browser_rows_that_other_places_name_are_drawn() {
    use egui_kittest::kittest::NodeT;
    let mut h = super::shell_harness();
    h.run_steps(3);
    for (cmd, row) in [(Cmd::Stock, "Browser: Stock"), (Cmd::Origin, "Browser: Work zero")] {
        let named = OTHER_PLACES.iter().any(|(c, why)| *c == cmd && why.contains("row of the setup in the Browser"));
        assert!(named, "{cmd:?} is named as a row of the Browser");
        let drawn = h.query_all_by_label(row).filter(|n| n.accesskit_node().bounding_box().is_some_and(|b| b.x1 > b.x0 && b.y1 > b.y0)).count();
        assert!(drawn >= 1, "the row {row:?} is drawn in the Browser");
    }
}

/// The rule of the UI owner (30 Dec, `docs/ui/design.md`): what changes the 3D view stands in
/// the bottom bar of the view, as a button or as a row of its Display menu, and nowhere else.
/// Each switch of the view is named here with the label of its row; a switch that is not a row
/// of the Display menu (or a button of the default bar) fails, and so does a switch that another
/// menu of the bar also has. The Browser has none (its eye of one object is no switch of the
/// view; a lasting preference stands in Settings).
const VIEW_SWITCHES: &[&str] = &[
    "All toolpaths",
    "Grid",
    "Origin axes",
    "Machine",
    "Work envelope",
    "Operator side",
    "Display mode",
    "Projection",
    "Measure features",
    "Look at a face",
];

fn labels_of(items: &[solidcraft_ui_kit::Item], out: &mut Vec<String>) {
    for i in items {
        out.push(i.label.clone());
        labels_of(&i.children, out);
    }
}

#[test]
fn each_switch_of_the_view_is_in_the_bottom_bar_and_in_no_other_menu() {
    let h = file_only();
    let state = &h.state().state;
    let mut display = Vec::new();
    labels_of(&crate::egui_app::display_menu::rows_for_tests(state, false), &mut display);
    for switch in VIEW_SWITCHES {
        assert!(display.iter().any(|l| l == switch), "{switch} is not a row of the Display menu: {display:?}");
    }
    let mut elsewhere = Vec::new();
    labels_of(&panes::view_menu_rows_for_tests(state), &mut elsewhere);
    for switch in VIEW_SWITCHES {
        assert!(!elsewhere.iter().any(|l| l == switch), "{switch} is also a row of the View menu of the top bar");
    }
}
