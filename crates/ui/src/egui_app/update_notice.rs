//! The `"Update available: vX.Y.Z"` notice (#2428 Part B), since #5955 a
//! kit toast over the view (`view_notices`), shown only when automatic
//! update checks are enabled and a strictly newer stable GitHub release is
//! recorded. Its Release notes button opens the release-notes link in the
//! browser cleanly; Part B never downloads or installs binaries.
//!
//! Provenance: our own glue over `camcraft_app::update_check`; no vendor
//! material consulted.

use camcraft_app::update_check::{ReleaseInfo, is_newer_version, is_safe_release_url};
use egui::Ui;

use super::browser_open;
use crate::build_info;
use crate::state::State;

fn result_id() -> egui::Id {
    egui::Id::unique("update-notes-browser-result")
}

/// The update notice to show in the UI, or `None` when disabled, missing, or
/// not strictly newer than this build's version.
pub(crate) fn visible_update(state: &State) -> Option<&ReleaseInfo> {
    if !state.check_for_updates {
        return None;
    }
    let info = state.update_available.as_ref()?;
    is_newer_version(build_info::VERSION, &info.version).then_some(info)
}

/// User-facing tooltip naming the version and release-notes link.
pub(crate) fn tooltip_text(info: &ReleaseInfo) -> String {
    format!(
        "CamCraft v{} is available.\nRelease notes: {}\nClick to open the release page.",
        info.version, info.release_notes_url
    )
}

/// The toast's words.
pub(crate) fn notice_text(info: &ReleaseInfo) -> String {
    format!("Update available: v{}", info.version)
}

/// The outcome of the last Release notes click, onto the status.
pub(super) fn take_browser_result(ctx: &egui::Context, state: &mut State) {
    let Some(result) = browser_open::take_result(ctx, result_id()) else {
        return;
    };
    match result {
        Ok(()) => {
            state.clear_reason("Browser");
            *state.status = String::from("Update: Opened release notes in the browser");
        }
        Err(error) => {
            let fallback = visible_update(state)
                .map(|u| u.release_notes_url.as_str())
                .unwrap_or("https://github.com/NeoTech/Camcraft/releases");
            state.fail("Browser", "Update: could not open the browser", format!("{error}. Open {fallback}"));
        }
    }
}

/// Open the release notes of `info`, when its link is a safe one.
pub(super) fn open_notes(ui: &Ui, state: &State, info: &ReleaseInfo) {
    if is_safe_release_url(&info.release_notes_url) {
        browser_open::open(ui, state.browser_build, "update-notes-browser", result_id(), &info.release_notes_url);
    }
}
