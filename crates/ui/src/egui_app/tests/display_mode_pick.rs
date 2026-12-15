//! Test helpers: the Display menu's mode rows (#5497, #5959) - find a row by
//! its mode, read which mode is checked, and pick a mode as a user does.
//! Provenance: our own test helpers over our own menu; no vendor material.

use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::state::DisplayMode;

type Toggled = egui::accesskit::Toggled;

/// Open the Display mode flyout, if it is not open. The menu stands above
/// the pill, so the topmost node of a label is the menu's row.
pub(super) fn open_modes(h: &mut Harness<'static, ShellUi>) {
    let shown = |h: &Harness<'static, ShellUi>| h.query_all_by_label(DisplayMode::Shaded.label()).any(|n| n.accesskit_node().toggled().is_some());
    if !shown(h) {
        topmost(h, crate::egui_app::display_menu::GROUP_MODE).click();
        h.run_steps(3);
    }
}

/// The topmost node of `label`.
fn topmost<'a>(h: &'a Harness<'static, ShellUi>, label: &'a str) -> egui_kittest::Node<'a> {
    h.query_all_by_label(label)
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("the label has a node")
}

/// The row of `mode` in the open flyout.
pub(super) fn mode_row<'a>(h: &'a Harness<'static, ShellUi>, mode: DisplayMode) -> egui_kittest::Node<'a> {
    h.query_all_by_label(mode.label())
        .filter(|n| n.accesskit_node().toggled().is_some())
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("the mode has a row in the open flyout")
}

/// The modes whose row shows the check (opens the flyout).
pub(super) fn checked_modes(h: &mut Harness<'static, ShellUi>) -> Vec<DisplayMode> {
    open_modes(h);
    let h = &*h;
    DisplayMode::ALL.into_iter().filter(|m| mode_row(h, *m).accesskit_node().toggled() == Some(Toggled::True)).collect()
}

/// Pick `mode` from the open menu, as a user does.
pub(super) fn pick_mode(h: &mut Harness<'static, ShellUi>, mode: DisplayMode) {
    open_modes(h);
    mode_row(h, mode).click();
    h.run_steps(3);
}
