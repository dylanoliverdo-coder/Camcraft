//! #4498: the menu set of revD (File, Edit, View, Operations, Window, Help),
//! the command table's mapping onto it, the View > Panels and View > Theme
//! submenus, the "…" rule for their rows, and the overflow at 700 px.
//! Gate map: covers ui::egui_app::panes.
//! Provenance: our own tests over our own menus; no vendor material.

use std::collections::BTreeSet;

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

type H = Harness<'static, ShellUi>;

fn open_menu(h: &mut H, title: &str) {
    h.get_by_role_and_label(Role::Button, &format!("{title} menu")).click();
    h.run_steps(2);
}

/// The submenu row of `title`'s menu: the ribbon's door has the same name,
/// so the row is the one button that the menu's opening added.
fn door<'a>(h: &'a mut H, title: &str, label: &'a str) -> egui_kittest::Node<'a> {
    let before: Vec<egui::Rect> = h.query_all_by_role_and_label(Role::Button, label).map(|n| n.rect()).collect();
    open_menu(h, title);
    h.query_all_by_role_and_label(Role::Button, label)
        .find(|n| !before.contains(&n.rect()))
        .unwrap_or_else(|| panic!("no menu row {label:?}"))
}

fn button(h: &H, label: &str) -> bool {
    h.query_all_by_role_and_label(Role::Button, label).count() > 0
}

/// The menu titles, and their order, are the revD set.
#[test]
fn the_menu_titles_and_their_order_are_the_revd_set() {
    let titles: Vec<&str> = panes::Menu::ALL.iter().map(|m| m.title()).collect();
    assert_eq!(titles, ["File", "Edit", "View", "Operations", "Window", "Help"]);
}

/// Each table row with a menu is on exactly one menu, and each command of
/// the menus (the operation doors and kinds too) is listed one time.
#[test]
fn every_command_in_the_table_appears_in_exactly_one_menu() {
    let mut seen: Vec<&str> = Vec::new();
    for m in panes::Menu::ALL {
        seen.extend(panes::menu_rows(m).iter().map(|r| r.id));
    }
    let listed: BTreeSet<&str> = seen.iter().copied().collect();
    assert_eq!(listed.len(), seen.len(), "a command is on two menus: {seen:?}");
    let table: BTreeSet<&str> = panes::TABLE.iter().filter(|r| r.menu.is_some()).map(|r| r.id).collect();
    assert_eq!(listed, table, "a table command is on no menu");
    assert!(panes::TABLE.iter().all(|r| r.menu.is_some()), "each command of the table has a menu");
    assert!(panes::menu_rows(panes::Menu::Help).is_empty(), "Help lists no table command");
    for machine in crate::machine_modes::MACHINE_MODES.iter().map(|(k, _, _)| *k) {
        let cmds: Vec<String> = panes::menu_cmds(machine).into_iter().map(panes::id_of).collect();
        let once: BTreeSet<&String> = cmds.iter().collect();
        assert_eq!(once.len(), cmds.len(), "{}: a command is listed twice", machine.word());
    }
}

/// View lists Panels and Theme as submenus; Panels toggles a panel and
/// Theme queues the theme and colour-vision commands.
#[test]
fn view_menu_has_panels_and_theme_submenus() {
    let mut h = shell_harness();
    h.run();
    door(&mut h, "View", "Panels").click();
    // #5959: a click opens the kit flyout; it measures for a frame first.
    assert!(super::menu_acts::run_until(&mut h, |h| h.query_by_role_and_label(Role::CheckBox, "Machines").is_some()), "Panels shows");
    for row in ["Browser", "Properties", "Machines"] {
        assert!(h.query_by_role_and_label(Role::CheckBox, row).is_some(), "View > Panels row {row:?}");
    }
    for row in ["Panel setups\u{2026}", "Reset layout"] {
        assert!(button(&h, row), "View > Panels row {row:?}");
    }
    let viewport = h.get_by_role_and_label(Role::CheckBox, "Viewport");
    assert!(viewport.accesskit_node().is_disabled(), "the viewport row is inert");
    h.get_by_role_and_label(Role::CheckBox, "Machines").click();
    h.run_steps(3);
    assert!(h.state().state.panels_open.get(crate::state::Panel::Machines), "View > Panels > Machines opens the pane");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    door(&mut h, "View", "Theme").click();
    assert!(super::menu_acts::run_until(&mut h, |h| h.query_by_role_and_label(Role::CheckBox, "Light").is_some()), "Theme shows");
    for row in ["Dark", "Light"] {
        assert!(h.query_by_role_and_label(Role::CheckBox, row).is_some(), "View > Theme row {row:?}");
    }
    assert!(button(&h, "Browse\u{2026}"), "View > Theme > Browse… opens a file pick");
    // #5959: the caption is the kit's heading, painted in capitals.
    let painted: Vec<String> = super::structural::painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(painted.iter().any(|t| *t == panes::COLOUR_VISION.to_uppercase()), "the colour-vision caption");
    assert!(h.query_all_by_role(Role::CheckBox).count() >= 2 + camcraft_app::schema::ColorVision::ALL.len(), "the colour-vision modes");
    h.get_by_role_and_label(Role::CheckBox, "Light").click();
    h.run_steps(3);
    assert_eq!(
        camcraft_app::commands::theme_of(&h.state().state.session_prefs),
        camcraft_app::schema::ThemeRef::Named("light".to_owned()),
        "View > Theme > Light selects the light theme"
    );
}

/// #5964: View > Theme keeps the short list (the kit's themes are not
/// rows of it) and its "More themes…" row opens the Settings window, whose
/// theme list has every theme.
#[test]
fn view_theme_more_themes_opens_the_full_list() {
    let mut h = shell_harness();
    h.run();
    door(&mut h, "View", "Theme").click();
    assert!(super::menu_acts::run_until(&mut h, |h| button(h, "More themes\u{2026}")), "the row shows");
    assert!(h.query_by_role_and_label(Role::CheckBox, "Nord").is_none(), "no kit theme in the short list");
    h.get_by_role_and_label(Role::Button, "More themes\u{2026}").click();
    h.run_steps(3);
    assert!(h.state().state.settings.open, "the row opens the Settings window");
}

/// The submenu rows follow the "…" rule too: Panel setups and Browse open a
/// dialog or a prompt, and no other row of the two submenus ends with it.
#[test]
fn submenu_rows_end_with_an_ellipsis_only_where_they_open_a_dialog() {
    assert_eq!(panes::dots("Panel setups..."), "Panel setups\u{2026}");
    assert_eq!(panes::dots("Browse..."), "Browse\u{2026}");
    assert_eq!(panes::dots("Reset layout"), "Reset layout");
    let h = shell_harness();
    let mut texts: Vec<String> = crate::egui_app::layout::ROWS.iter().map(|r| panes::dots(crate::egui_app::layout::row_label(*r))).collect();
    texts.extend(h.state().state.theme_options().iter().map(|(l, _)| panes::dots(l)));
    let dotted: Vec<&String> = texts.iter().filter(|t| t.ends_with('\u{2026}')).collect();
    assert_eq!(dotted, ["Panel setups\u{2026}", "Browse\u{2026}"], "the rows that end with the ellipsis");
    assert!(texts.iter().all(|t| !t.contains("...")), "no row ends with three dots: {texts:?}");
}

/// The tops of every button with this label (the ribbon's cell has the same
/// name as a menu row, so a test compares the tops before and after).
fn tops(h: &H, label: &str) -> Vec<i32> {
    h.query_all_by_role_and_label(Role::Button, label).map(|n| n.rect().top().round() as i32).collect()
}

/// Operations lists Setups, Stock, Origin, the section submenus, Generate,
/// then Simulate, Paths, Deviate, top to bottom; Window lists Tools only.
#[test]
fn operations_and_window_menus_list_their_rows_in_order() {
    let order = ["Setups", "Stock", "Origin", "Milling 2D", panes::GENERATE_NAME, "Simulate", "Paths", "Deviate"];
    let mut h = shell_harness();
    h.run();
    let before: Vec<Vec<i32>> = order.iter().map(|r| tops(&h, r)).collect();
    open_menu(&mut h, "Operations");
    let ys: Vec<i32> = order
        .iter()
        .zip(&before)
        .map(|(r, b)| tops(&h, r).into_iter().find(|t| !b.contains(t)).unwrap_or_else(|| panic!("no Operations menu row {r:?}")))
        .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "Operations rows run in the decided order: {order:?} at {ys:?}");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    let gone = ["Setups", "Stock", "Origin", "Paths", "Simulate", "Deviate"];
    let before: Vec<Vec<i32>> = gone.iter().map(|r| tops(&h, r)).collect();
    let tools = tops(&h, "Tools");
    open_menu(&mut h, "Window");
    assert!(tops(&h, "Tools").iter().any(|t| !tools.contains(t)), "Window row Tools");
    for (r, b) in gone.iter().zip(&before) {
        assert!(tops(&h, r).iter().all(|t| b.contains(t)), "{r:?} is not a Window row");
    }
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    open_menu(&mut h, "Help");
    assert!(button(&h, "Tips") && button(&h, "User guide"), "the Help menu lists Tips and User guide");
}

/// Each menu after File is in the bar or behind "More", and it opens with
/// its first row, at 700 px (the quick actions leave first) and at 420 px
/// (the menus leave too).
fn each_menu_reachable_at(width: f32) {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(width, 768.0));
    h.run_steps(4);
    let bar_bottom = 8.0 + panes::menu_bar_h(&theme::current());
    let first_rows = [("Edit", "Undo"), ("View", "Panels"), ("Operations", "Setups"), ("Window", "Tools"), ("Help", "Tips")];
    let mut through_more = 0;
    for (menu, row) in first_rows {
        let in_bar = h
            .query_all_by_role_and_label(Role::Button, &format!("{menu} menu"))
            .any(|n| n.rect().top() < bar_bottom && n.rect().right() <= width && n.rect().left() >= 0.0);
        if in_bar {
            open_menu(&mut h, menu);
        } else {
            through_more += 1;
            h.get_by_role_and_label(Role::Button, panes::MORE).click();
            h.run_steps(3);
            let door = h
                .query_all_by_role_and_label(Role::Button, menu)
                .find(|n| n.rect().top() >= bar_bottom - 1.0)
                .unwrap_or_else(|| panic!("{width} px: {menu} is neither in the bar nor in More"));
            door.click();
            h.run_steps(4);
        }
        assert!(button(&h, row), "{width} px: the {menu} menu lists {row:?}");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    }
    if width < 500.0 {
        assert!(through_more > 0, "at {width} px a menu is behind More");
    }
}

/// At 700 px and at a narrower width the "More" menu keeps every menu.
#[test]
fn the_700_px_overflow_still_reaches_every_menu() {
    each_menu_reachable_at(700.0);
    each_menu_reachable_at(420.0);
}
