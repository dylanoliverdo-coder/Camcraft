//! The Settings button (#2428 Part B). Since #4493 it opens and closes
//! the Settings window (`settings_window.rs`), which holds the per-user
//! preferences; the one-row dropdown is gone. Since #5232 it is the
//! application bar's gear (`panes/app_bar.rs`).
//!
//! Provenance: our own button following `home.rs`; no vendor material
//! consulted.

use crate::state::State;

/// Accessible button label in the application bar.
pub(super) const SETTINGS: &str = "Settings";

/// The button's hover text.
pub(super) const TIP: &str = "Open the Settings window: appearance, graphics, graphics device and updates";

/// A click opens the Settings window, or closes it as Cancel does when it
/// is up (#5957: every setting goes back).
pub(super) fn toggle(state: &mut State) {
    if state.settings.open {
        super::settings_window::cancel(state);
    } else {
        super::settings_window::open(state);
    }
}
