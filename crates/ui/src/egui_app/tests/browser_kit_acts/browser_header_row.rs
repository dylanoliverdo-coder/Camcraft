//! #6302: the Browser header keeps Expand all and Collapse all on one row at the default pane
//! width (the second row hid the tree's top). #9962: the View drop-down left the header; its
//! switches are rows of the Display menu of the bottom bar, and its three windows are rows of
//! the Library menu.
//! Gate map: covers ui::egui_app::browser_pane.
//! Provenance: our own test over our own UI; no HSMWorks material.

use camcraft_app::commands::theme_set;
use camcraft_app::schema::ThemeRef;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

type BrowserHarness = Harness<'static, ShellUi>;

fn browser_shell(shell: ShellUi) -> BrowserHarness {
    Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, shell)
}

#[test]
fn expand_all_and_collapse_all_share_one_row_at_the_default_width_and_the_header_has_no_view_door() {
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(1366.0, 768.0)] {
        let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        assert!(h.query_by_role_and_label(Role::ComboBox, "View").is_none(), "the View drop-down is gone");
        let card = h.state().dock.rect_of(&Tab::Browser).expect("Browser card");
        let expand = h.get_by_role_and_label(Role::Button, "Expand all").rect();
        let collapse = h.get_by_role_and_label(Role::Button, "Collapse all").rect();
        assert!((collapse.top() - expand.top()).abs() < 1.0, "Collapse all on the same row: {collapse:?} {expand:?}");
        assert!(expand.right() <= collapse.left(), "in order, no overlap");
        assert!(expand.left() - card.left() < 20.0, "Expand all stands at the left: {expand:?} in {card:?}");
    }
}

#[test]
fn narrow_browser_controls_stay_reachable_in_dark_and_light() {
    let _guard = snapshot_guard();
    for theme_name in ["light", "dark"] {
        let mut h = Harness::builder().with_size(Vec2::new(960.0, 640.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme_name.into()));
        h.state_mut().dock.set_width(&Tab::Browser, 160.0);
        h.run_steps(4);
        let card = h.state().dock.rect_of(&Tab::Browser).expect("Browser card");
        for label in ["Expand all", "Collapse all"] {
            let control = h.get_by_role_and_label(Role::Button, label);
            assert!(card.contains_rect(control.rect()), "{theme_name}: {label} fits inside the narrow Browser card");
        }
        let (expand, collapse) = (h.get_by_label("Expand all").rect(), h.get_by_label("Collapse all").rect());
        assert!((expand.top() - collapse.top()).abs() < 1.0 || collapse.top() > expand.bottom() - 1.0, "{theme_name}: one row or wrapped under, never over each other");
    }
}

/// The switches that the drop-down had keep their reasons on hover, in the Display menu: with
/// no machine the machine rows are off, and the tip of each row is its reason (the kit shows a
/// row's tip on hover).
#[test]
fn disabled_view_switches_keep_their_hover_reasons_in_the_display_menu() {
    let h = browser_shell(ShellUi::blank());
    let rows = crate::egui_app::display_menu::rows_for_tests(&h.state().state, false);
    let show = rows.iter().find(|r| r.label == crate::egui_app::display_menu::GROUP_SHOW).expect("the Show flyout");
    for (name, reason) in [
        (crate::egui_app::display_menu::ENVELOPE, "Mount a machine on the active setup to show its work envelope."),
        (crate::operator_side::SWITCH, crate::operator_side::TIP_OFF),
        (crate::machine_view::LABEL, crate::machine_view::TIP_NO_MACHINE),
    ] {
        let row = show.children.iter().find(|c| c.label == name).unwrap_or_else(|| panic!("{name} is a row of the Show flyout"));
        assert!(!row.enabled, "{name} is unavailable on an empty document");
        assert_eq!(row.tip.as_deref(), Some(reason), "{name} explains why it is unavailable");
    }
    // The rows are drawn too (opened by real clicks), and off.
    let mut h = h;
    super::super::open_view_menu(&mut h);
    for name in [crate::egui_app::display_menu::ENVELOPE, crate::operator_side::SWITCH, crate::machine_view::LABEL] {
        assert!(super::super::view_row(&h, name).accesskit_node().is_disabled(), "{name} is drawn off");
    }
}

/// The three windows of the old drop-down are rows of the Library menu and open the same
/// window for the active setup.
#[test]
fn the_library_menu_opens_what_the_old_drop_down_opened() {
    for (row, open) in [
        ("Tools…", (|s: &State| s.tool_library.is_some()) as fn(&State) -> bool),
        ("Machines…", |s: &State| s.machines_pane.window.is_some()),
        ("Post processors…", |s: &State| s.post_window.is_some()),
    ] {
        let mut h = browser_shell(ShellUi::seeded());
        h.run_steps(3);
        assert!(!open(&h.state().state), "{row}: the input state: closed");
        h.get_by_label("Library menu").click();
        h.run_steps(3);
        h.get_by_label(row).click();
        h.run_steps(3);
        assert!(open(&h.state().state), "{row}: opens its window");
    }
}
