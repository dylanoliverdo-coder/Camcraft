//! #5534: the presets, the ground shadow and the ambient occlusion are rows
//! of the Settings window's Graphics section, not of the Display menu. Each
//! row changes the same state field as before and keeps the same
//! `view.json` key; an old file loads unchanged; the Display menu fits a
//! 1366 x 768 window without a scroll.
//!
//! Provenance: our own tests over our own window and menu; no vendor material.
//! Gate map: covers ui::egui_app::settings_graphics, ui::egui_app::display_menu,
//! ui::display_quality, ui::state_view, app::view through the State handoff.

use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::display_quality::QualityPreset;
use crate::egui_app::settings_graphics as rows;
use crate::egui_app::settings_window::Section;
use crate::state::DisplayMode;
use camcraft_app::view;

type Toggled = egui::accesskit::Toggled;

const PERFORMANCE: &str = QualityPreset::Performance.label();
const QUALITY: &str = QualityPreset::Quality.label();

/// A shell with the Settings window open on Graphics through real presses.
fn open_graphics(file: &std::path::Path) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.view_store = Some(file.to_path_buf());
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, crate::egui_app::settings_drop::SETTINGS).click();
    h.run_steps(4);
    h.get_by_label(Section::Graphics.label()).click();
    h.run_steps(2);
    h
}

/// The folder of a test's view file; removed when the test ends.
struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap_or(&self.0));
    }
}

fn temp_file(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-5534-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d.join(view::FILE_NAME)
}

fn checked(h: &Harness<'static, ShellUi>, label: &str) -> Option<Toggled> {
    h.get_by_label(label).accesskit_node().toggled()
}

fn switches(h: &Harness<'static, ShellUi>) -> (bool, bool) {
    let st = &h.state().state;
    (st.ground_shadow, st.ambient_occlusion)
}

fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(2);
}

#[test]
fn each_graphics_switch_is_on_the_settings_page_and_sets_the_same_field() {
    let file = temp_file("fields");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    for label in [PERFORMANCE, QUALITY, rows::GROUND_SHADOW, rows::AMBIENT_OCCLUSION] {
        assert!(h.query_by_label(label).is_some(), "row {label:?}");
    }
    assert_eq!(switches(&h), (false, false));
    press(&mut h, rows::GROUND_SHADOW);
    assert_eq!(switches(&h), (true, false), "Ground shadow sets its field only");
    assert_eq!(checked(&h, rows::GROUND_SHADOW), Some(Toggled::True));
    press(&mut h, rows::AMBIENT_OCCLUSION);
    assert_eq!(switches(&h), (true, true));
    press(&mut h, rows::GROUND_SHADOW);
    assert_eq!(switches(&h), (false, true));
    assert!(h.state().state.settings.open, "a choice keeps the window open");
    assert!(h.state().state.pending.is_empty(), "a graphics switch is view state, never a command");
}

#[test]
fn a_preset_sets_its_switches_and_one_changed_switch_leaves_no_preset() {
    let file = temp_file("preset");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    let active = |h: &Harness<'static, ShellUi>| (checked(h, PERFORMANCE), checked(h, QUALITY));
    assert_eq!(active(&h), (Some(Toggled::True), Some(Toggled::False)), "the start is Performance");
    press(&mut h, QUALITY);
    assert_eq!(switches(&h), (true, true));
    assert_eq!(QualityPreset::active(h.state().state.effects()), Some(QualityPreset::Quality));
    press(&mut h, rows::AMBIENT_OCCLUSION);
    assert_eq!(switches(&h), (true, false));
    assert_eq!(active(&h), (Some(Toggled::False), Some(Toggled::False)), "no preset is active");
    press(&mut h, PERFORMANCE);
    assert_eq!(switches(&h), (false, false));
    assert!(h.state().state.pending.is_empty());
}

#[test]
fn wireframe_disables_the_two_switches_and_keeps_their_values() {
    let file = temp_file("wire");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    press(&mut h, QUALITY);
    let off = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).accesskit_node().is_disabled();
    assert!(!off(&h, rows::GROUND_SHADOW) && !off(&h, rows::AMBIENT_OCCLUSION));
    for mode in [DisplayMode::Wireframe, DisplayMode::WireframeSeeThrough] {
        h.state_mut().state.display = mode;
        h.run_steps(2);
        assert!(off(&h, rows::GROUND_SHADOW) && off(&h, rows::AMBIENT_OCCLUSION), "{mode:?}");
        assert_eq!(switches(&h), (true, true), "the values stay for the next shaded mode");
    }
    h.state_mut().state.display = DisplayMode::Shaded;
    h.run_steps(2);
    assert!(!off(&h, rows::GROUND_SHADOW));
}

#[test]
fn the_switches_are_kept_under_the_same_view_file_keys() {
    let file = temp_file("kept");
    let mut h = open_graphics(&file);
    press(&mut h, rows::GROUND_SHADOW);
    super::settings_window::apply(&mut h);
    let (prefs, note) = view::load(&file);
    assert_eq!(note, None);
    assert!(prefs.ground_shadow && !prefs.ambient_occlusion, "one switch is written on Apply");
    press(&mut h, QUALITY);
    super::settings_window::apply(&mut h);
    let (prefs, _) = view::load(&file);
    assert!(prefs.ground_shadow && prefs.ambient_occlusion, "a preset is written on Apply");
    let text = std::fs::read_to_string(&file).expect("read the view file");
    assert!(text.contains("\"ground_shadow\"") && text.contains("\"ambient_occlusion\""), "the key names: {text}");
    let _ = std::fs::remove_dir_all(file.parent().expect("folder"));
}

#[test]
fn an_older_view_file_loads_the_same_values() {
    let file = temp_file("old");
    // A file written before this move: the same keys, set by the old menu.
    std::fs::write(
        &file,
        r#"{"format":"camcraft-view/1","view":{"display":"shaded","ground_shadow":true,"ambient_occlusion":false}}"#,
    )
    .expect("write the old file");
    let mut st = State::new();
    st.load_view_from(&file);
    assert!(st.ground_shadow && !st.ambient_occlusion, "the stored values are worn");
    assert_eq!(st.display, DisplayMode::Shaded);
    // And the Settings page shows them.
    let mut h = shell_harness();
    h.state_mut().state.load_view_from(&file);
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, crate::egui_app::settings_drop::SETTINGS).click();
    h.run_steps(4);
    h.get_by_label(Section::Graphics.label()).click();
    h.run_steps(2);
    assert_eq!(checked(&h, rows::GROUND_SHADOW), Some(Toggled::True));
    assert_eq!(checked(&h, rows::AMBIENT_OCCLUSION), Some(Toggled::False));
    let _ = std::fs::remove_dir_all(file.parent().expect("folder"));
}

#[test]
fn the_display_menu_has_no_graphics_rows_and_keeps_its_rows_reachable() {
    // #6191: at the rule's minimum window (was 1366 x 768).
    let mut h = Harness::builder()
        .with_size(super::fit_rule::MIN_WINDOW)
        .with_pixels_per_point(1.0)
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let button = hud(h.state()).nav_rect(viewport_hud::Nav::Display);
    click_viewport(&mut h, button.center());
    assert!(h.state().state.display_menu_open);
    for gone in [PERFORMANCE, QUALITY, rows::GROUND_SHADOW, rows::AMBIENT_OCCLUSION] {
        assert!(h.query_by_label(gone).is_none(), "{gone:?} left the Display menu");
    }
    // #6191: the first and the last row stay reachable in the view (was:
    // "nothing waits behind a scroll"); the last row stands above the button.
    let pane = super::layout::leaf_rect(&h.state().dock, &Tab::Viewport).expect("the viewport leaf");
    super::fit_rule::assert_reachable(
        &mut h,
        "Display menu",
        pane,
        &[crate::egui_app::display_menu::LOOK_AT_FACE, crate::egui_app::display_menu::GROUP_PROJECTION],
    );
    let bottom = h.get_by_label(crate::egui_app::display_menu::GROUP_PROJECTION).rect();
    assert!(bottom.bottom() <= button.min.y, "the last row is above the button");
}

/// The Graphics reset covers the shading rows that moved into the section:
/// the preset goes back to Performance and the reset is kept.
#[test]
fn graphics_reset_returns_the_shading_rows_to_the_performance_preset() {
    let file = temp_file("reset");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    press(&mut h, QUALITY);
    assert_eq!(switches(&h), (true, true));
    h.get_by_label(crate::egui_app::settings_window::RESET).click();
    h.run_steps(2);
    assert_eq!(switches(&h), (false, false), "the reset clears the shading switches");
    assert_eq!(QualityPreset::active(h.state().state.effects()), Some(QualityPreset::Performance));
    let (saved, _) = view::load(&file);
    assert!(!saved.ground_shadow && !saved.ambient_occlusion, "the reset is kept");
    // One switch changed by hand is reset too, and nothing else is queued.
    press(&mut h, rows::GROUND_SHADOW);
    h.get_by_label(crate::egui_app::settings_window::RESET).click();
    h.run_steps(2);
    assert_eq!(switches(&h), (false, false));
    assert!(h.state().state.pending.is_empty(), "the reset is view state, never a command");
}

/// A disabled row says why, on the check box (the kit's box and caption are one target).
#[test]
fn a_disabled_switch_names_the_wireframe_reason_on_hover() {
    let file = temp_file("why");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    h.ctx.all_styles_mut(|s| {
        s.interaction.tooltip_delay = 0.0;
        s.interaction.show_tooltips_only_when_still = false;
    });
    h.state_mut().state.display = DisplayMode::Wireframe;
    h.run_steps(2);
    for label in [rows::GROUND_SHADOW, rows::AMBIENT_OCCLUSION] {
        let pos = h.get_by_label(label).rect().center();
        h.hover_at(pos);
        h.run_steps(3);
        assert!(h.query_by_label(rows::NOT_IN_WIREFRAME).is_some(), "{label:?} says why it is off");
        // The kit's check box is one target, box and caption: the reason
        // goes away with the pointer, and the caption side says it too.
        h.hover_at(egui::pos2(0.0, 0.0));
        h.run_steps(3);
        assert!(h.query_by_label(rows::NOT_IN_WIREFRAME).is_none(), "{label:?}: the reason goes away");
        let rect = h.get_by_label(label).rect();
        h.hover_at(egui::pos2(rect.left() + 4.0, rect.center().y));
        h.run_steps(3);
        assert!(h.query_by_label(rows::NOT_IN_WIREFRAME).is_some(), "{label:?} says why on its caption");
    }
}
