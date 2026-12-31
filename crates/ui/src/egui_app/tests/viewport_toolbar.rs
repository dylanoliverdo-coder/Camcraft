//! #5892: the floating viewport toolbar carries the view and orientation
//! controls by default, the person adds, removes and reorders its buttons
//! (Settings > Viewport toolbar, or a right-click on the bar), the choice
//! survives a restart, "Restore page defaults" brings the default set back, and
//! each button runs its command-table command.
//! Provenance: our own tests over our own toolbar; no vendor material.
//! Gate map: covers ui::egui_app::viewport_toolbar, ui::egui_app::settings_toolbar,
//! ui::egui_app::viewport_bar, ui::state_prefs.

use std::path::PathBuf;

use camcraft_app::prefs::{self, FILE_NAME};
use egui::accesskit::Role;

use super::*;
use crate::egui_app::settings_window::{self, Section};
use crate::egui_app::viewport_toolbar::{self as bar, CATALOGUE, DEFAULT, MAX_ITEMS};
use crate::state::DisplayMode;
use viewport_bar::Nav;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-toolbar-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

fn pose(state: &State) -> (f64, f64, f64, [f64; 3]) {
    (state.cam.yaw, state.cam.pitch, state.cam.dist, state.cam.target)
}

fn view_name(state: &State) -> String {
    viewport_hud::caption::view_name(&state.cam)
}

/// The default set: view and orientation controls first (the standard
/// views, isometric, orbit, pan, zoom, fit), no job command.
#[test]
fn the_default_set_is_the_view_and_orientation_controls() {
    let state = State::new();
    assert_eq!(bar::items(&state), DEFAULT.to_vec());
    assert_eq!(
        DEFAULT,
        [Nav::Front, Nav::Top, Nav::Right, Nav::Iso, Nav::Orbit, Nav::Pan, Nav::Zoom, Nav::Frame, Nav::Paths]
    );
    for job in [Nav::Generate, Nav::Simulate, Nav::Post] {
        assert!(!DEFAULT.contains(&job), "{job:?}: job commands come after, only if the person adds them");
    }
    assert!(bar::is_default(&state));
}

/// Each catalogue button is a command-table command with a stable id.
#[test]
fn each_button_is_a_command_table_row_with_a_unique_id() {
    let mut ids = std::collections::BTreeSet::new();
    for kind in CATALOGUE {
        let cmd = bar::cmd_of(kind).expect("a catalogue button has a command");
        let row = panes::TABLE.iter().find(|r| r.cmd == cmd).expect("the command has a table row");
        assert_eq!(bar::id_of(kind), Some(row.id));
        assert!(ids.insert(row.id), "{}: two buttons share an id", row.id);
        assert_eq!(bar::nav_of_id(row.id), Some(kind), "{}: the id reads back", row.id);
    }
    assert_eq!(bar::cmd_of(Nav::Generate), Some(Cmd::Run), "Generate is the ribbon's command");
    assert_eq!(bar::cmd_of(Nav::Post), Some(Cmd::Post));
    assert_eq!(bar::cmd_of(Nav::Simulate), Some(Cmd::Simulate));
    assert_eq!(bar::cmd_of(Nav::Frame), Some(Cmd::Frame));
    assert_eq!(bar::cmd_of(Nav::Display), None, "the Display button opens a menu: no command");
}

/// A stored list reads as the buttons it names; an id of a newer build, a
/// repeat and the overflow are left out.
#[test]
fn a_stored_list_drops_unknown_ids_repeats_and_overflow() {
    let mut state = State::new();
    state.viewport_toolbar = Some(vec!["view.top".into(), "view.nope".into(), "view.top".into(), "inspect.frame".into()]);
    assert_eq!(bar::items(&state), vec![Nav::Top, Nav::Frame]);
    state.viewport_toolbar = Some(CATALOGUE.iter().filter_map(|k| bar::id_of(*k)).map(str::to_owned).collect());
    assert_eq!(bar::items(&state).len(), MAX_ITEMS, "the bar holds at most {MAX_ITEMS}");
    state.viewport_toolbar = Some(Vec::new());
    assert!(bar::items(&state).is_empty(), "an empty choice is kept: the Display button alone");
}

/// A list of which no id is known (a file from a newer build) reads as the
/// default set and is not rewritten until the person edits; an explicit
/// empty list stays empty.
#[test]
fn a_list_of_unknown_ids_reads_as_the_default_and_is_kept() {
    let store = temp_dir("unknown").join(FILE_NAME);
    std::fs::write(&store, r#"{"format":"camcraft-prefs/1","viewportToolbar":["view.hologram","view.nope"]}"#)
        .expect("write a newer build's file");
    let before = std::fs::read_to_string(&store).expect("read");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    assert_eq!(bar::items(&state), DEFAULT.to_vec(), "no known id: the default, not an empty bar");
    assert!(bar::is_default(&state));
    assert_eq!(std::fs::read_to_string(&store).expect("read"), before, "reading rewrites nothing");
    bar::remove(&mut state, Nav::Zoom);
    assert_eq!(bar::items(&state).len(), DEFAULT.len() - 1, "an edit starts from the default");
    assert_ne!(std::fs::read_to_string(&store).expect("read"), before, "the edit is written");
}

/// Add, remove and reorder are written to the per-user file at once and
/// read back after a restart.
#[test]
fn the_choice_survives_a_restart() {
    let store = temp_dir("keep").join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    bar::remove(&mut state, Nav::Front);
    bar::add(&mut state, Nav::Generate);
    bar::shift(&mut state, Nav::Generate, -1);
    let want = vec![Nav::Top, Nav::Right, Nav::Iso, Nav::Orbit, Nav::Pan, Nav::Zoom, Nav::Frame, Nav::Generate, Nav::Paths];
    assert_eq!(bar::items(&state), want);
    assert!(!bar::is_default(&state));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.viewport_toolbar.as_ref().map(Vec::len), Some(9), "written at the edit");
    assert!(!state.history.is_dirty(), "a preference is not an unsaved change");

    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert_eq!(bar::items(&restarted), want, "the order survives a restart");
}

/// Reset brings the default set back and removes the key from the file.
#[test]
fn reset_brings_back_the_default_set() {
    let store = temp_dir("reset").join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    bar::remove(&mut state, Nav::Zoom);
    bar::add(&mut state, Nav::Post);
    assert!(!bar::is_default(&state));
    bar::reset(&mut state);
    assert_eq!(bar::items(&state), DEFAULT.to_vec());
    assert!(prefs::load(&store).0.viewport_toolbar.is_none(), "no choice is stored for the default");
    assert!(!std::fs::read_to_string(&store).unwrap_or_default().contains("viewportToolbar"));
    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert!(bar::is_default(&restarted));
}

/// The bar refuses a button twice and a button over the limit, by name.
#[test]
fn a_full_bar_and_a_repeat_are_refused_by_name() {
    let mut state = State::new();
    bar::add(&mut state, Nav::Front);
    assert!(state.status.contains("already on the toolbar"), "{}", state.status);
    for kind in [Nav::Back, Nav::Left, Nav::Bottom, Nav::Projection] {
        bar::add(&mut state, kind);
    }
    assert_eq!(bar::items(&state).len(), MAX_ITEMS);
    bar::add(&mut state, Nav::Post);
    assert!(state.status.contains("holds"), "{}", state.status);
    assert_eq!(bar::items(&state).len(), MAX_ITEMS);
}

/// The widest bar still fits a 1024-wide window with room beside it.
#[test]
fn the_fullest_bar_fits_a_small_window() {
    let w = viewport_bar::full_w_for(MAX_ITEMS);
    assert!(w + 48.0 <= 560.0, "{w}");
}

/// Each button runs the command of its table row: the standard views turn
/// the camera, the tools latch, the toggles flip, fit equals the ribbon's Frame.
#[test]
fn each_button_runs_its_command() {
    for (kind, name) in [
        (Nav::Front, "Front"),
        (Nav::Back, "Back"),
        (Nav::Left, "Left"),
        (Nav::Right, "Right"),
        (Nav::Top, "Top"),
        (Nav::Bottom, "Bottom"),
    ] {
        let mut state = State::new();
        bar::press(&mut state, kind);
        assert_eq!(view_name(&state), name, "{kind:?}");
    }
    let mut state = State::new();
    bar::press(&mut state, Nav::Iso);
    let mut want = State::new();
    crate::actions::view_iso(&mut want);
    assert_eq!(pose(&state), pose(&want), "Iso is the house isometric");

    for (kind, mode) in [(Nav::Orbit, DragMode::Orbit), (Nav::Pan, DragMode::Pan), (Nav::Zoom, DragMode::Zoom)] {
        let mut state = State::new();
        bar::press(&mut state, kind);
        assert_eq!(state.nav_tool, Some(mode), "{kind:?}");
    }

    let (mut a, mut b) = (State::new(), State::new());
    a.cam.dist = 7.0;
    b.cam.dist = 7.0;
    bar::press(&mut a, Nav::Frame);
    panes::run_cmd(Cmd::Frame, &mut b);
    assert_eq!(pose(&a), pose(&b), "fit is the ribbon's Frame");

    let mut state = State::new();
    let before = state.cam.projection;
    bar::press(&mut state, Nav::Projection);
    assert_ne!(state.cam.projection, before);

    let mut state = State::new();
    bar::press(&mut state, Nav::Wire);
    assert_eq!(state.display, DisplayMode::Wireframe);

    let mut state = State::new();
    let shown = state.show_all_paths;
    bar::press(&mut state, Nav::Paths);
    assert_ne!(state.show_all_paths, shown);
}

/// A job command that the ribbon would grey out says why and does nothing.
#[test]
fn a_greyed_job_command_says_why() {
    let mut state = State::new();
    assert!(!bar::live(&state, Nav::Generate));
    bar::press(&mut state, Nav::Generate);
    assert!(state.status.contains("Select an operation first"), "{}", state.status);
    bar::press(&mut state, Nav::Simulate);
    assert!(state.sim.is_none());
    assert!(state.status.contains("Generate a toolpath first"), "{}", state.status);
}

/// A click on a default button in the shell runs its command.
#[test]
fn a_click_on_a_button_runs_it_in_the_shell() {
    let mut h = shell_harness();
    h.run();
    press_nav(&mut h, Nav::Top);
    assert_eq!(view_name(&h.state().state), "Top");
    press_nav(&mut h, Nav::Front);
    assert_eq!(view_name(&h.state().state), "Front");
    press_nav(&mut h, Nav::Pan);
    assert_eq!(h.state().state.nav_tool, Some(DragMode::Pan));
    for kind in DEFAULT {
        assert_ne!(hud(h.state()).nav_rect(kind), egui::Rect::ZERO, "{kind:?} stands on the bar");
        h.get_by_role_and_label(Role::Button, viewport_bar::label(kind));
    }
}

/// A button added on the page stands on the bar in the shell.
#[test]
fn a_chosen_set_is_what_the_shell_draws() {
    let mut h = shell_harness();
    h.run();
    bar::remove(&mut h.state_mut().state, Nav::Zoom);
    bar::add(&mut h.state_mut().state, Nav::Back);
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, viewport_bar::label(Nav::Zoom)).is_none());
    h.get_by_role_and_label(Role::Button, viewport_bar::label(Nav::Back)).click();
    h.run_steps(3);
    assert_eq!(view_name(&h.state().state), "Back", "the added button works where it stands");
}

fn open_page(dir: &std::path::Path) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(dir.join(FILE_NAME));
    h.run();
    settings_window::open_at(&mut h.state_mut().state, Section::Toolbar);
    h.run_steps(4);
    h
}

/// The Settings page removes, adds, reorders and resets, and keeps the file.
#[test]
fn the_settings_page_edits_and_resets_the_bar() {
    let dir = temp_dir("page");
    let mut h = open_page(&dir);
    h.query_all_by_role_and_label(Role::Button, "Remove").next().expect("a Remove row").click();
    h.run_steps(3);
    assert_eq!(bar::items(&h.state().state)[0], Nav::Top, "Front is gone");
    h.get_by_role_and_label(Role::Button, "Back view").click();
    h.run_steps(3);
    assert_eq!(bar::items(&h.state().state).last(), Some(&Nav::Back), "an added button goes last");
    h.query_all_by_role_and_label(Role::Button, "Right").next().expect("a Right row").click();
    h.run_steps(3);
    let items = bar::items(&h.state().state);
    assert_eq!((items[0], items[1]), (Nav::Right, Nav::Top), "Top moved one place to the right");
    super::settings_window::apply(&mut h);
    assert_eq!(prefs::load(&dir.join(FILE_NAME)).0.viewport_toolbar.map(|l| l.len()), Some(items.len()));
    super::settings_window::press(&mut h, settings_window::RESET);
    assert!(bar::is_default(&h.state().state), "Restore page defaults brings the default set back");
    super::settings_window::apply(&mut h);
    assert!(prefs::load(&dir.join(FILE_NAME)).0.viewport_toolbar.is_none());
}

/// A right-click on the toolbar opens its Settings page.
#[test]
fn a_right_click_on_the_bar_opens_the_page() {
    let mut h = shell_harness();
    h.run();
    let p = hud(h.state()).nav_rect(Nav::Top).center();
    set_pos(&mut h, p);
    button_at(&mut h, egui::PointerButton::Secondary, p, true);
    button_at(&mut h, egui::PointerButton::Secondary, p, false);
    h.run_steps(2);
    assert!(h.state().state.settings.open);
    assert_eq!(h.state().state.settings.section, Section::Toolbar as usize);
}
