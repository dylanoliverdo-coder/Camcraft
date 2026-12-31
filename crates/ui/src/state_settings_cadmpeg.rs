//! The cadmpeg path of the Settings window (#1876, #6566): its held
//! write, its typed draft and Cancel's write-back. Split from
//! `state_settings.rs` (#7382) to keep it under the 400-line rule.
//! Provenance: our own code, moved unchanged.

#[cfg(not(target_arch = "wasm32"))]
use camcraft_app::prefs;

use super::super::State;
use super::SettingsSnapshot;

/// The cadmpeg path of the window. Desktop only, as its setters are
/// (`state_prefs.rs`): a browser cannot start a program.
#[cfg(not(target_arch = "wasm32"))]
impl State {
    /// Write the held cadmpeg path; a refused write is noted in `failed`
    /// and, with `keep`, stays held.
    pub(super) fn write_held_cadmpeg(&mut self, keep: bool, failed: &mut Vec<String>) {
        let Some(path) = self.prefs_hold.cadmpeg.take() else { return };
        match self.write_cadmpeg_path(path.clone()) {
            Ok(()) => self.prefs_hold.wrote_cadmpeg = true,
            Err(why) => {
                if keep {
                    self.prefs_hold.cadmpeg = Some(path);
                }
                failed.push(why);
            }
        }
    }

    /// Keep the typed cadmpeg path, if one is typed and differs from the
    /// kept one; a refusal is named where it happens.
    pub(crate) fn commit_cadmpeg_draft(&mut self) -> Result<(), String> {
        let Some(text) = self.prefs_hold.cadmpeg_draft.take() else { return Ok(()) };
        if text.trim() == self.cadmpeg_path().unwrap_or_default() || self.set_cadmpeg_path(&text) {
            return Ok(());
        }
        Err(self.status.clone())
    }

    /// A partly failed Apply of this window can have written a new path
    /// already: write the snapshot's back. A path another writer put in the
    /// file stays.
    pub(super) fn restore_cadmpeg_file(&mut self, snapshot: &SettingsSnapshot) {
        if std::mem::take(&mut self.prefs_hold.wrote_cadmpeg)
            && let Some(store) = self.prefs_store.clone()
            && prefs::load(&store).0.cadmpeg_path != snapshot.cadmpeg_file
        {
            let _ = self.write_cadmpeg_path(snapshot.cadmpeg_file.clone());
        }
    }
}

/// #6566: the browser shell has no cadmpeg row: nothing is held or written.
#[cfg(target_arch = "wasm32")]
impl State {
    pub(super) fn write_held_cadmpeg(&mut self, _keep: bool, _failed: &mut Vec<String>) {
        self.prefs_hold.cadmpeg = None;
    }
    pub(crate) fn commit_cadmpeg_draft(&mut self) -> Result<(), String> {
        self.prefs_hold.cadmpeg_draft = None;
        Ok(())
    }
    pub(super) fn restore_cadmpeg_file(&mut self, snapshot: &SettingsSnapshot) {
        let _ = &snapshot.cadmpeg_file;
        self.prefs_hold.wrote_cadmpeg = false;
    }
}
