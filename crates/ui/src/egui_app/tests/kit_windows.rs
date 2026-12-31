//! #5958: Help's Tips and Keyboard shortcuts and the Panel setups window
//! draw through the kit's `Window`. The kit's title row names each window
//! and its close button closes it; Escape closes the top one only; Enter
//! never closes one. None of them changes the document.
//! Provenance: our own tests over our own shell; no vendor material.
//!
//! Gate map (#5958): covers ui::egui_app::kit_window, ui::egui_app::tips,
//! ui::egui_app::panel_setups.

use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

/// The three windows: how each opens, its title, and whether it is open.
#[derive(Clone, Copy, Debug)]
enum Win {
    Tips,
    Shortcuts,
    PanelSetups,
}

impl Win {
    const ALL: [Win; 3] = [Win::Tips, Win::Shortcuts, Win::PanelSetups];

    fn title(self) -> &'static str {
        match self {
            Win::Tips => "Tips",
            Win::Shortcuts => "Keyboard shortcuts",
            Win::PanelSetups => "Save current setup",
        }
    }

    fn set(self, h: &mut H, open: bool) {
        let st = &mut h.state_mut().state;
        match self {
            Win::Tips => st.tips_open = open,
            Win::Shortcuts => st.shortcuts_open = open,
            Win::PanelSetups => st.panel_setups_open = open,
        }
    }

    fn is_open(self, h: &H) -> bool {
        let st = &h.state().state;
        match self {
            Win::Tips => st.tips_open,
            Win::Shortcuts => st.shortcuts_open,
            Win::PanelSetups => st.panel_setups_open,
        }
    }
}

fn opened(win: Win) -> H {
    let mut h = shell_harness();
    win.set(&mut h, true);
    h.run_steps(3);
    h
}

/// The window's rect, from its AccessKit node.
fn window_rect(h: &H, title: &str) -> Option<egui::Rect> {
    h.query_all_by_role(Role::Window).find(|n| n.accesskit_node().label().as_deref() == Some(title)).map(|n| n.rect())
}

/// One key press as the shell receives it, then one frame.
fn press(h: &mut H, key: egui::Key) {
    h.key_press(key);
    h.step();
    h.run_steps(2);
}

#[test]
fn each_window_has_the_kit_title_row_and_its_close_button_closes_it() {
    for win in Win::ALL {
        let mut h = opened(win);
        let Some(rect) = window_rect(&h, win.title()) else {
            panic!("{win:?}: the window is not open");
        };
        let version = h.state().state.doc_version;
        let history = h.state().state.history.done_len();
        // The kit's title row: the close button, named by our catalog.
        let close = h
            .get_all_by_role_and_label(Role::Button, crate::egui_app::layout::KIT_CLOSE)
            .find(|b| rect.expand(1.0).contains_rect(b.rect()))
            .unwrap_or_else(|| panic!("{win:?}: no close button in the window {rect:?}"));
        assert!(!close.accesskit_node().is_disabled(), "{win:?}: the close button is enabled");
        close.click();
        h.run_steps(3);
        assert!(!win.is_open(&h), "{win:?}: the close button closes the window");
        assert!(window_rect(&h, win.title()).is_none(), "{win:?}: the window is gone");
        assert_eq!(h.state().state.doc_version, version, "{win:?}: closing changes no document");
        assert_eq!(h.state().state.history.done_len(), history, "{win:?}: closing is no command");
    }
}

#[test]
fn escape_closes_each_window() {
    for win in Win::ALL {
        let mut h = opened(win);
        let history = h.state().state.history.done_len();
        press(&mut h, egui::Key::Escape);
        assert!(!win.is_open(&h), "{win:?}: Escape closes the window");
        assert_eq!(h.state().state.history.done_len(), history, "{win:?}: Escape is no command");
    }
}

#[test]
fn enter_never_closes_a_window() {
    for win in Win::ALL {
        let mut h = opened(win);
        press(&mut h, egui::Key::Enter);
        assert!(win.is_open(&h), "{win:?}: Enter leaves the window open");
        assert!(window_rect(&h, win.title()).is_some(), "{win:?}: the window still shows");
    }
}

#[test]
fn escape_closes_the_top_window_and_leaves_the_one_under_it() {
    let mut h = opened(Win::Tips);
    Win::Shortcuts.set(&mut h, true);
    h.run_steps(3);
    press(&mut h, egui::Key::Escape);
    assert!(!Win::Shortcuts.is_open(&h), "the newer window is on top: Escape closes it");
    assert!(Win::Tips.is_open(&h), "the window under it stays open");
    press(&mut h, egui::Key::Escape);
    assert!(!Win::Tips.is_open(&h), "the next Escape closes the next window");
}

#[test]
fn a_closed_window_opens_again_from_its_door() {
    let mut h = opened(Win::Tips);
    press(&mut h, egui::Key::Escape);
    assert!(!Win::Tips.is_open(&h));
    h.get_by_role_and_label(Role::Button, "Help").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Tips").click();
    h.run_steps(3);
    assert!(window_rect(&h, "Tips").is_some(), "Help > Tips opens the window again");
}

#[test]
fn a_long_tip_wraps_inside_the_window_and_is_not_cut() {
    let h = opened(Win::Tips);
    let Some(win) = window_rect(&h, "Tips") else { panic!("the Tips window is not open") };
    let os = if h.ctx.os().is_mac() { "macos" } else { "linux" };
    let tip = camcraft_app::mcp::tips::all().expect("the shared tips")[0].for_os(os);
    let text = h.get_by_label(&tip.text).rect();
    assert!(win.expand(1.0).contains_rect(text), "the tip {text:?} stays in the window {win:?}");
    // Two lines or more: the text wraps to the window's width.
    assert!(text.height() > 24.0, "the long tip wraps: {text:?}");
}
