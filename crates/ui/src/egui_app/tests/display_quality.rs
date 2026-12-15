//! The Display menu's Look at entries, and the line width and anti-aliasing
//! of the Settings window.
//!
//! #2834: "Look at a work plane" turns the view to face the plane of the
//! clicked origin axis. The presets, the ground shadow and the ambient
//! occlusion of #2834 moved to the Settings window (#5534): their tests are
//! in `settings_graphics.rs`.
//!
//! #2958: the "Line width" and "Anti-aliasing" entries, since #4493 in the
//! Graphics section of the Settings window (not the Display menu). A pick is a
//! per-user view setting: it goes out to the view file at once, survives a
//! restart, queues no command, and Ctrl+Z does not take it back. Another
//! view setting never resets it. An anti-aliasing count that the graphics
//! device does not offer is a disabled entry, and a pick of it is refused
//! by name and not kept.
//!
//! Provenance: our own tests over our own menu and shell; no vendor material.
//! Gate map: covers ui::egui_app::display_menu, ui::egui_app::settings_window, ui::display_quality,
//! ui::look_at_plane, ui::state_view, app::view through the State handoff.

use std::path::PathBuf;

use camcraft_app::view::{self, Antialias, FILE_NAME, LineWidth};
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::egui_app::display_menu as menu;
use crate::egui_app::settings_window as settings;

fn open_menu() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run();
    let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
    click_viewport(&mut h, p);
    assert!(h.state().state.display_menu_open, "a press on Display opens the menu");
    h
}

fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    // #655: with IBM Plex the menu's rows pass the room above the Display
    // button and scroll (#4491); the last row sits half under the edge. The
    // row scrolls into view first, and egui 0.37's scroll settles over
    // several frames.
    h.get_by_label(label).scroll_to_me();
    h.run_steps(10);
    h.get_by_label(label).click();
    h.run_steps(2);
}

/// The camera's forward direction (into the screen).
fn forward(h: &Harness<'static, ShellUi>) -> [f64; 3] {
    let (_, _, (x, y, z)) = h.state().state.cam.view_basis();
    [x, y, z]
}

#[test]
fn look_at_turns_the_view_to_face_a_picked_work_plane() {
    let mut h = open_menu();
    press(&mut h, menu::LOOK_AT_PLANE);
    assert!(h.state().state.look_at_plane_armed, "the entry arms the plane pick");
    assert!(!h.state().state.look_at_armed, "the face pick is not armed");
    assert!(!h.state().state.display_menu_open, "the menu moves away for the click");
    assert_eq!(h.state().state.status, crate::look_at_plane::ARMED);
    // The X axis of the first origin in the view: its plane is YZ, and the
    // house view does not face it.
    let marks = crate::look_at_plane::axis_marks(&h.state().state);
    let mark = marks.iter().find(|m| m.axis == 0).expect("an origin shows its X axis").clone();
    let p = egui::pos2(
        mark.from[0] + (mark.to[0] - mark.from[0]) * 0.7,
        mark.from[1] + (mark.to[1] - mark.from[1]) * 0.7,
    );
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    assert!(dot(forward(&h), mark.normal) > -0.99, "the house view does not face the plane yet");
    let (target, dist) = (h.state().state.cam.target, h.state().state.cam.dist);
    click_viewport(&mut h, p);
    let st = &h.state().state;
    assert!(
        dot(forward(&h), mark.normal) < -0.999_999,
        "the view looks straight at the plane: {:?} vs {:?}",
        forward(&h),
        mark.normal
    );
    assert_eq!((st.cam.target, st.cam.dist), (target, dist), "the view turns; it does not pan or zoom");
    assert!(!st.look_at_plane_armed, "one click, then the pick is off");
    assert_eq!(st.status, crate::look_at_plane::done("YZ", &mark.origin));
    assert!(st.pending.is_empty(), "Look at is view state, never a command");
}

#[test]
fn a_click_on_the_origin_point_gives_the_xy_work_plane() {
    let mut h = shell_harness();
    h.run();
    crate::look_at_plane::arm(&mut h.state_mut().state, true);
    let marks = crate::look_at_plane::axis_marks(&h.state().state);
    let z = marks.iter().find(|m| m.axis == 2).expect("an origin shows its Z axis").clone();
    // Two px from the origin point, on the side away from the Z axis line.
    let along = [z.to[0] - z.from[0], z.to[1] - z.from[1]];
    let len = along[0].hypot(along[1]).max(1.0);
    let p = [z.from[0] - along[0] / len * 2.0, z.from[1] - along[1] / len * 2.0];
    let picked = crate::look_at_plane::pick(&h.state().state, p).expect("the origin point is within reach");
    assert_eq!((picked.axis, picked.origin.as_str()), (2, z.origin.as_str()), "the origin point gives Z");
    click_viewport(&mut h, egui::pos2(p[0], p[1]));
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    assert!(dot(forward(&h), z.normal) < -0.999_999, "the view looks down the Z axis of the origin");
    assert_eq!(h.state().state.status, crate::look_at_plane::done("XY", &z.origin));
}

#[test]
fn look_at_a_plane_away_from_each_axis_changes_nothing_and_says_so() {
    let mut h = shell_harness();
    h.run();
    crate::look_at_plane::arm(&mut h.state_mut().state, true);
    let cam = forward(&h);
    // Just inside the pane's top-left corner: no origin axis is there.
    let ([x0, y0], _) = h.state().state.viewport_rect;
    let p = egui::pos2(x0 + 6.0, y0 + 6.0);
    assert!(crate::look_at_plane::pick(&h.state().state, [p.x, p.y]).is_none());
    click_viewport(&mut h, p);
    let st = &h.state().state;
    assert_eq!(forward(&h), cam, "a miss does not move the view");
    assert_eq!(st.status, crate::look_at_plane::MISS);
    assert!(!st.look_at_plane_armed);
}

#[test]
fn arming_one_look_at_pick_disarms_the_other() {
    let mut h = open_menu();
    press(&mut h, menu::LOOK_AT_FACE);
    assert!(h.state().state.look_at_armed && !h.state().state.look_at_plane_armed);
    let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
    click_viewport(&mut h, p);
    press(&mut h, menu::LOOK_AT_PLANE);
    assert!(!h.state().state.look_at_armed && h.state().state.look_at_plane_armed, "one pick at a time");
}

// ---- #2958: the line width and the anti-aliasing ----

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-quality-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    std::fs::canonicalize(&d).expect("canonical folder")
}

/// A shell that writes `file`, with the Settings window open on its
/// Graphics section through real presses (#4493: the line width and the
/// anti-aliasing left the Display menu).
fn open_menu_kept(file: &std::path::Path, offered: &[u32]) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.view_store = Some(file.to_path_buf());
    h.state_mut().state.samples_offered = offered.to_vec();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, crate::egui_app::settings_drop::SETTINGS).click();
    // The window is centred: let its sizing pass settle before a click.
    h.run_steps(4);
    h.get_by_label(settings::Section::Graphics.label()).click();
    h.run_steps(2);
    assert!(h.state().state.settings.open, "a press on Settings opens the window");
    h
}

fn disabled(h: &Harness<'static, ShellUi>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

#[test]
fn the_defaults_are_one_and_a_half_points_and_four_samples() {
    let state = State::new();
    assert_eq!((state.line_width, state.antialias), (LineWidth::Normal, Antialias::X4));
    assert_eq!(state.samples_offered, vec![1, 4], "headless keeps the WebGPU guaranteed counts");
}

#[test]
fn the_settings_graphics_section_offers_the_line_widths_and_the_antialiasing() {
    let h = open_menu_kept(&temp_dir("labels").join(FILE_NAME), &[1, 4]);
    for label in [settings::LINE_WIDTH, settings::ANTIALIAS, "1 pt", "1.5 pt", "2 pt", "3 pt", "Off", "2x", "4x"] {
        assert!(h.query_by_label(label).is_some(), "entry {label:?}");
    }
    assert!(h.query_by_label("Line width").is_some());
}

/// #5962 slice 2: the seam rows run left to right, so each choice row
/// reads from the lightest choice to the heaviest, as it did before.
#[test]
fn the_graphics_choices_read_lightest_first() {
    let h = open_menu_kept(&temp_dir("order").join(FILE_NAME), &[1, 4]);
    for row in [&["1 pt", "1.5 pt", "2 pt", "3 pt"][..], &["Off", "2x", "4x"], &["Performance", "Quality"]] {
        let x: Vec<f32> = row.iter().map(|l| h.get_by_role_and_label(egui::accesskit::Role::Button, l).rect().min.x).collect();
        assert!(x.windows(2).all(|w| w[0] < w[1]), "{row:?} reads left to right: {x:?}");
    }
}

#[test]
fn a_line_width_pick_is_kept_survives_a_restart_and_undo_leaves_it() {
    let file = temp_dir("width").join(FILE_NAME);
    let mut h = open_menu_kept(&file, &[1, 4]);
    // The seed document is already unsaved; the pick must not change that.
    let dirty = h.state().state.history.is_dirty();
    h.get_by_label("2 pt").click();
    h.run_steps(2);
    assert_eq!(h.state().state.line_width, LineWidth::Bold);
    assert!(h.state().state.settings.open, "a choice applies at once and keeps the window open");
    assert!(h.state().state.pending.is_empty(), "a view setting queues no command");
    super::settings_window::apply(&mut h);
    assert_eq!(view::load(&file).0.line_width, LineWidth::Bold, "the pick goes out to the file on Apply");
    assert_eq!(h.state().state.history.is_dirty(), dirty, "a view setting is not an unsaved change");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(h.state().state.line_width, LineWidth::Bold, "undo leaves the width");
    // The gizmo-name switch writes the same file: it keeps the width.
    h.state_mut().state.set_gizmo_names(false);
    assert_eq!(view::load(&file).0.line_width, LineWidth::Bold, "another view setting never resets it");
    let mut restarted = State::new();
    restarted.load_view_from(&file);
    assert_eq!(restarted.line_width, LineWidth::Bold, "the width survives a restart");
}

#[test]
fn an_offered_antialias_pick_is_kept_and_an_unoffered_one_is_disabled() {
    let file = temp_dir("aa").join(FILE_NAME);
    let mut h = open_menu_kept(&file, &[1, 4]);
    assert!(disabled(&h, "2x"), "2x is not offered on WebGPU's guaranteed counts");
    assert!(!disabled(&h, "Off") && !disabled(&h, "4x"));
    // The reason of the unoffered count shows on hover (the kit's
    // `disabled_reasons`); an offered count shows none.
    h.ctx.all_styles_mut(|s| {
        s.interaction.tooltip_delay = 0.0;
        s.interaction.show_tooltips_only_when_still = false;
    });
    let why = settings::antialias_refusal(&h.state().state, Antialias::X2).expect("2x is refused here");
    let pos = h.get_by_label("2x").rect().center();
    h.hover_at(pos);
    h.run_steps(3);
    assert!(h.query_by_label(&why).is_some(), "2x names why it cannot be picked: {why}");
    let pos = h.get_by_label("4x").rect().center();
    h.hover_at(pos);
    h.run_steps(3);
    assert!(h.query_by_label(&why).is_none(), "an offered count shows no reason");
    h.get_by_label("Off").click();
    h.run_steps(2);
    assert_eq!(h.state().state.antialias, Antialias::Off);
    super::settings_window::apply(&mut h);
    assert_eq!(view::load(&file).0.antialias, Antialias::Off, "kept on Apply");
    // A device that offers 2x enables the entry.
    let h = open_menu_kept(&file, &[1, 2, 4]);
    assert!(!disabled(&h, "2x"), "an offered 2x is live");
}

#[test]
fn a_pick_of_an_unoffered_count_is_refused_by_name_and_not_kept() {
    let file = temp_dir("refuse").join(FILE_NAME);
    let mut state = State::new();
    state.view_store = Some(file.clone());
    state.select_antialias(Antialias::X2);
    assert_eq!(state.antialias, Antialias::X4, "the refused pick is not worn");
    assert!(state.status.contains("anti-aliasing 2x not selected"), "refused by name: {}", state.status);
    assert!(!file.exists(), "nothing is written for a refusal");
    state.samples_offered = vec![1, 2, 4];
    state.select_antialias(Antialias::X2);
    assert_eq!(state.antialias, Antialias::X2, "an offered count is kept");
    assert_eq!(view::load(&file).0.antialias, Antialias::X2);
}

/// The line width segments say what `line_label` says.
#[test]
fn the_line_width_segments_are_the_line_labels() {
    let words: Vec<String> = LineWidth::ALL.iter().map(|&w| settings::line_label(w)).collect();
    assert_eq!(words, crate::egui_app::settings_graphics::LINE_NAMES);
}

/// A click on the segment that is already chosen runs no pick: the status
/// line stays and nothing is written.
#[test]
fn a_click_on_the_chosen_segment_runs_no_pick() {
    let file = temp_dir("reclick").join(FILE_NAME);
    let mut h = open_menu_kept(&file, &[1, 4]);
    *h.state_mut().state.status = "sentinel status".to_owned();
    for label in ["1.5 pt", "4x", "Performance"] {
        h.get_by_label(label).click();
        h.run_steps(2);
        assert!(h.state().state.status.contains("sentinel status"), "{label}: the status line is kept");
    }
    super::settings_window::apply(&mut h);
    assert!(!file.exists(), "nothing changed: nothing is written");
}
