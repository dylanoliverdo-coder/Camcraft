//! #2428 Part B: startup update check UI, the top-band `"Settings"` button
//! (since #4493 it opens the Settings window, whose Updates section holds
//! the toggle), and `"Update available: vX.Y.Z"` title-bar notice.
//!
//! Provenance: our own structural and behaviour tests over `ShellUi` and
//! temp `prefs.json` stores; never contacts GitHub or touches user files.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use camcraft_app::prefs::{self, FILE_NAME};
use camcraft_app::update_check::ReleaseInfo;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

use super::super::settings_drop::SETTINGS;
use super::super::settings_window::{CHECK_FOR_UPDATES, Section};
use super::settings_window::row_check;
use super::super::update_notice;
use super::*;
use crate::update_check::CheckOutcome;

fn temp_store(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-update-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test prefs folder");
    dir.join(FILE_NAME)
}

fn sample_release(version: &str) -> ReleaseInfo {
    ReleaseInfo {
        version: version.to_owned(),
        release_notes_url: format!("https://github.com/NeoTech/Camcraft/releases/tag/v{version}"),
    }
}

/// #5955: the update notice is a kit toast over the view; its words are
/// painted, its Release notes button is a kit button.
fn notice_at(h: &Harness<'static, ShellUi>, label: &str) -> Option<egui::Pos2> {
    super::structural::painted(h).into_iter().find(|(t, _)| t == label).map(|(_, p)| p)
}

fn any_notice(h: &Harness<'static, ShellUi>) -> bool {
    super::structural::painted(h).iter().any(|(t, _)| t.contains("Update available"))
        || h.query_by_label(super::super::view_notices::RELEASE_NOTES).is_some()
}

#[test]
fn title_bar_hides_update_notice_by_default_and_when_up_to_date() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(2);
    assert!(!any_notice(&h), "default state shows no update notice");

    h.state_mut().state.update_available = Some(sample_release(crate::build_info::VERSION));
    h.run_steps(2);
    assert!(!any_notice(&h), "same version as current build stays hidden");

    h.state_mut().state.update_available = Some(sample_release("0.24.0"));
    h.run_steps(2);
    assert!(!any_notice(&h), "older version stays hidden");

    let delay = crate::egui_app::view_pass::state_redraw_delay(
        &h.state().state,
        Duration::MAX,
        false,
    );
    assert_eq!(delay, None, "idle update state requests no background redraws");
}

#[test]
fn title_bar_shows_update_notice_when_newer_release_is_injected_and_opens_notes_on_click() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    let info = sample_release("99.0.0");
    h.state_mut().state.browser_build = true;
    h.state_mut().state.update_available = Some(info.clone());
    h.run_steps(3);

    let label = "Update available: v99.0.0";
    assert_eq!(update_notice::notice_text(&info), label);
    let tip = update_notice::tooltip_text(&info);
    assert!(tip.contains("v99.0.0") && tip.contains(&info.release_notes_url), "{tip}");
    // #5955: a kit toast at the view's bottom right, not a ribbon pill.
    let at = notice_at(&h, label).expect("the toast paints the notice");
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    assert!(at.x > x1 - 420.0 && at.x < x1 && at.y > y0 && at.y < y1, "the toast sits in the view's right-hand column: {at:?} in {x0}..{x1}");
    let button = super::super::view_notices::RELEASE_NOTES;

    let before_ids = h.state().state.history.done_entry_ids();
    let before_ver = h.state().state.doc_version;
    let before_dirty = h.state().state.history.is_dirty();
    h.get_by_role_and_label(Role::Button, button).click();
    h.step();
    let urls: Vec<_> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(open) => Some(open),
            _ => None,
        })
        .collect();
    assert_eq!(urls.len(), 1, "one click opens release notes URL");
    assert_eq!(urls[0].url, info.release_notes_url);
    assert!(urls[0].new_tab);
    h.run();
    assert_eq!(h.state().state.history.done_entry_ids(), before_ids);
    assert_eq!(h.state().state.doc_version, before_ver);
    assert_eq!(h.state().state.history.is_dirty(), before_dirty);

    let delay = crate::egui_app::view_pass::state_redraw_delay(
        &h.state().state,
        Duration::MAX,
        false,
    );
    assert_eq!(delay, None, "visible update notice still sleeps when idle");
}

#[test]
fn settings_toggle_persists_check_for_updates_and_hides_notice_without_dirtying_document() {
    let _g = snapshot_guard();
    let store = temp_store("toggle");
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    h.state_mut().state.load_prefs_from(store.clone());
    h.state_mut().state.update_available = Some(sample_release("99.1.0"));
    h.run_steps(2);

    assert!(!h.state().state.history.is_dirty());
    assert!(notice_at(&h, "Update available: v99.1.0").is_some(), "the update toast shows");
    let before_ids = h.state().state.history.done_entry_ids();
    let before_ver = h.state().state.doc_version;

    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    // The window is centred: let its sizing pass settle before a click.
    h.run_steps(4);
    super::settings_window::tab(&mut h, Section::Updates);
    assert_eq!(row_check(&h, CHECK_FOR_UPDATES).accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_label(CHECK_FOR_UPDATES).click();
    h.run_steps(2);

    assert!(!h.state().state.check_for_updates);
    assert!(h.state().state.settings.open, "a setting shows at once; the window stays open");
    assert!(!any_notice(&h), "turning off update checks hides the update toast");
    assert_eq!(h.state().state.history.done_entry_ids(), before_ids);
    assert_eq!(h.state().state.doc_version, before_ver);
    assert!(!h.state().state.history.is_dirty());

    super::settings_window::apply(&mut h);
    let (saved, note) = prefs::load(&store);
    assert_eq!(note, None);
    assert!(!saved.check_for_updates);

    let mut restarted = State::new();
    restarted.load_prefs_from(store.clone());
    assert!(!restarted.check_for_updates, "disabled setting survives restart");

    assert_eq!(row_check(&h, CHECK_FOR_UPDATES).accesskit_node().toggled(), Some(Toggled::False));
    h.get_by_label(CHECK_FOR_UPDATES).click();
    h.run_steps(2);
    assert!(h.state().state.check_for_updates);
    super::settings_window::apply(&mut h);
    assert!(prefs::load(&store).0.check_for_updates);
}

#[test]
fn background_outcome_updates_timestamp_silently_and_shows_available_update() {
    let _g = snapshot_guard();
    let store = temp_store("rx");
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(store.clone());
    let initial_status = h.state().state.status.clone();

    let (tx, rx) = mpsc::channel();
    h.state_mut().state.install_update_rx_for_test(rx);
    tx.send(CheckOutcome {
        checked_at_utc: Some(1_795_348_555),
        update: None,
    })
    .expect("send silent outcome");
    h.run_steps(2);
    assert_eq!(h.state().state.status, initial_status, "silent on no-update/error");
    assert_eq!(h.state().state.last_update_check_utc, Some(1_795_348_555));
    assert_eq!(prefs::load(&store).0.last_update_check_utc, Some(1_795_348_555));
    assert!(!any_notice(&h));

    let (tx, rx) = mpsc::channel();
    h.state_mut().state.install_update_rx_for_test(rx);
    tx.send(CheckOutcome {
        checked_at_utc: Some(1_795_435_000),
        update: Some(sample_release("99.2.0")),
    })
    .expect("send upgrade outcome");
    h.run_steps(2);
    assert_eq!(h.state().state.last_update_check_utc, Some(1_795_435_000));
    assert_eq!(prefs::load(&store).0.last_update_check_utc, Some(1_795_435_000));
    assert!(notice_at(&h, "Update available: v99.2.0").is_some(), "the update toast shows");
}

#[test]
fn the_update_toast_closes_for_this_session() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.state_mut().state.update_available = Some(sample_release("99.3.0"));
    h.run_steps(3);
    assert!(notice_at(&h, "Update available: v99.3.0").is_some(), "the update toast shows");
    let at = notice_at(&h, "Update available: v99.3.0").expect("painted");
    let ids = h.state().state.history.done_entry_ids();
    // The toast's close, where the kit published its handle.
    let (_, spot) = solidcraft_ui_registry::handles("toast:update:close").into_iter().next().expect("the toast's close");
    assert!(spot.x > at.x, "the close is at the toast's right");
    let close = h.query_all_by_role(Role::Button).find(|n| n.rect().contains(spot)).expect("the close button");
    close.click();
    h.run_steps(3);
    assert!(!any_notice(&h), "its close hides it");
    assert!(h.state().state.update_available.is_some(), "the recorded release stays");
    assert_eq!(h.state().state.history.done_entry_ids(), ids, "closing a toast is no edit");
}
