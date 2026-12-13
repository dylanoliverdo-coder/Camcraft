//! #5957: the Settings window works on a snapshot, as SolidCraft's kit
//! Preferences window does (`solidcraft_ui_kit::prefs_window`). While the
//! window is open each choice shows at once, but the per-user files
//! (`prefs.json`, `view.json`) are held: Apply and OK write them (a write
//! that fails is named in the Issues card and keeps the window open),
//! Cancel (Esc, the title bar's close, the app bar's gear) puts every
//! setting of the window back as it was and writes nothing that the
//! window changed.
//! None of these settings is a document command or on the undo history
//! (#877), so Apply makes no undo step.
//! Provenance: our own wiring of the kit's public `Host` trait (MIT OR
//! Apache-2.0 at the pinned rev; decision 655) over our own setters.

use std::sync::atomic::{AtomicBool, Ordering};

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::{ColorVision, ThemeRef};
use camcraft_app::update_check::ReleaseInfo;
use camcraft_app::view::{Antialias, LineWidth, UiScale};
use solidcraft_ui_kit::prefs_window;

use super::{CommandKind, ErrorScope, State};
use camcraft_app::prefs;

#[path = "state_settings_follow.rs"]
mod follow;
use follow::follow;

/// Every setting that a page of the Settings window changes.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingValues {
    theme: ThemeRef,
    color_vision: ColorVision,
    ui_scale: UiScale,
    line_width: LineWidth,
    antialias: Antialias,
    ground_shadow: bool,
    ambient_occlusion: bool,
    show_gizmo_names: bool,
    import_tool_holders: bool,
    ai_offline_only: bool,
    check_for_updates: bool,
    regenerate_linked: bool,
    viewport_toolbar: Option<Vec<String>>,
    /// The held cadmpeg path change (`None`: the file's path stands).
    cadmpeg: Option<Option<String>>,
}

/// What Cancel puts back: the values, and the update notice that turning
/// the update check off hides.
#[derive(Clone, Debug)]
pub struct SettingsSnapshot {
    values: SettingValues,
    update_notice: Option<ReleaseInfo>,
    /// The cadmpeg path the file stated when the snapshot was taken: a
    /// partly failed Apply can have written a new one.
    cadmpeg_file: Option<String>,
}

/// The hold on the per-user files while the Settings window is open: a
/// write asked for meanwhile is noted, and done at Apply, OK or Cancel.
#[derive(Debug, Default)]
pub struct PrefsHold {
    on: bool,
    /// A field of the window holds the keys (the cadmpeg path): the
    /// window's search leaves them and Esc does not close the window.
    pub(crate) keys: bool,
    /// The field that holds the keys drew this frame; when it did not
    /// (another page is shown), it holds them no longer.
    pub(crate) keys_drawn: bool,
    /// The cadmpeg path being typed, not yet kept: it is kept when the
    /// field is left, the page changes, or OK / Apply is pressed, and it
    /// goes with the window on Cancel.
    pub(crate) cadmpeg_draft: Option<String>,
    /// What Cancel puts back: the kit's snapshot, with each setting that
    /// changed from outside the window (a shortcut, a menu) moved along,
    /// so Cancel takes back only what the window changed.
    base: Option<SettingValues>,
    /// The settings as the window last left them.
    seen: Option<SettingValues>,
    prefs: AtomicBool,
    view: AtomicBool,
    cadmpeg: Option<Option<String>>,
    /// This window wrote a cadmpeg path into the file in an Apply that did
    /// not finish (another file was refused): Cancel writes the old one
    /// back. A path another writer put there is never touched.
    wrote_cadmpeg: bool,
}

impl PrefsHold {
    /// True (and the write noted) while the files are held.
    pub(super) fn skip_prefs(&self) -> bool {
        if self.on {
            self.prefs.store(true, Ordering::Relaxed);
        }
        self.on
    }

    pub(super) fn skip_view(&self) -> bool {
        if self.on {
            self.view.store(true, Ordering::Relaxed);
        }
        self.on
    }

    /// Hold a checked cadmpeg path change; false when nothing is held.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn hold_cadmpeg(&mut self, path: Option<String>) -> bool {
        if self.on {
            self.cadmpeg = Some(path);
        }
        self.on
    }

    /// The held cadmpeg path change, if one is held.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn cadmpeg(&self) -> Option<&Option<String>> {
        self.cadmpeg.as_ref()
    }
}

impl State {
    /// Hold the per-user files (the window is open).
    pub(crate) fn hold_prefs(&mut self) {
        self.prefs_hold.on = true;
    }

    /// True while the per-user files are held.
    pub(crate) fn holds_prefs(&self) -> bool {
        self.prefs_hold.on
    }

    /// Write what the hold kept back; `keep` holds again after (Apply,
    /// OK). A refused preferences write is named in the Issues card and on
    /// the status line; a refused view write is named on the status line.
    /// Both are returned; with `keep` they stay held, so the next Apply or
    /// OK tries them again.
    pub(crate) fn write_held_prefs(&mut self, keep: bool) -> Result<(), String> {
        self.prefs_hold.on = false;
        let mut failed = Vec::new();
        self.write_held_cadmpeg(keep, &mut failed);
        if self.prefs_hold.prefs.swap(false, Ordering::Relaxed) {
            match self.save_prefs() {
                Ok(()) => self.prefs_save_failure = None,
                Err(why) => {
                    self.prefs_save_failure = Some(why.clone());
                    self.prefs_hold.prefs.store(keep, Ordering::Relaxed);
                    failed.push(format!("settings not kept: the preferences file cannot be written: {why}"));
                }
            }
        }
        if self.prefs_hold.view.swap(false, Ordering::Relaxed)
            && let Err(why) = self.save_view()
        {
            self.prefs_hold.view.store(keep, Ordering::Relaxed);
            failed.push(format!("settings not kept: the view file cannot be written: {why}"));
        }
        self.prefs_hold.on = keep;
        // The cadmpeg refusal is named where it happens.
        for why in failed.iter().filter(|w| w.starts_with("settings not kept")) {
            self.refuse(ErrorScope::Setup, why.clone());
        }
        if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
    }

    /// A theme or colour-vision pick of the window, made at once (a
    /// queued command would land after the window's frame, where Cancel
    /// would take it for a change from outside).
    pub(crate) fn settings_pick(&mut self, cmd: CommandKind) {
        match cmd {
            CommandKind::SelectTheme(theme) => self.select_theme(theme),
            CommandKind::SelectColorVision(mode) => self.select_color_vision(mode),
            other => self.pending.push_back(other),
        }
    }

    /// Before the window draws: a setting that changed since it last drew
    /// was changed from outside it; Cancel keeps that change.
    pub(crate) fn settings_frame_start(&mut self) {
        self.prefs_hold.keys_drawn = false;
        let now = self.setting_values();
        if let (Some(seen), Some(base)) = (self.prefs_hold.seen.as_ref(), self.prefs_hold.base.as_mut()) {
            follow(base, seen, &now);
        }
    }

    /// After the window drew: the field that holds the keys lets them go
    /// when it was not drawn (its draft is kept, or refused by name), and
    /// the window's state is noted for the next frame.
    pub(crate) fn settings_frame_end(&mut self) {
        if !self.settings.open {
            self.prefs_hold.keys = false;
            self.prefs_hold.base = None;
            self.prefs_hold.seen = None;
            return;
        }
        if !self.prefs_hold.keys_drawn {
            self.prefs_hold.keys = false;
            let _ = self.commit_cadmpeg_draft();
        }
        if self.prefs_hold.base.is_none() {
            self.prefs_hold.base = self.settings.snapshot().map(|s| s.values.clone());
        }
        self.prefs_hold.seen = Some(self.setting_values());
    }

    fn setting_values(&self) -> SettingValues {
        SettingValues {
            theme: theme_of(&self.world),
            color_vision: color_vision_of(&self.world),
            ui_scale: self.ui_scale,
            line_width: self.line_width,
            antialias: self.antialias,
            ground_shadow: self.ground_shadow,
            ambient_occlusion: self.ambient_occlusion,
            show_gizmo_names: self.show_gizmo_names,
            import_tool_holders: self.import_tool_holders,
            ai_offline_only: self.ai_chat.offline_only,
            check_for_updates: self.check_for_updates,
            regenerate_linked: self.regenerate_linked,
            viewport_toolbar: self.viewport_toolbar.clone(),
            cadmpeg: self.prefs_hold.cadmpeg.clone(),
        }
    }

    /// Put every setting of the window back as `snapshot` holds it, and
    /// note a file write only for a file whose values changed (Cancel of
    /// an unchanged window writes nothing). A theme or colour-vision mode
    /// that no longer passes its check (its file went away) cannot come
    /// back: that is named in the Issues card, the current one stays, and
    /// the rest goes back, so the window still closes.
    fn restore_settings(&mut self, snapshot: &SettingsSnapshot) {
        let base = self.prefs_hold.base.clone();
        let s = base.as_ref().unwrap_or(&snapshot.values);
        let now = self.setting_values();
        let mut failed = Vec::new();
        // The pair goes back as one: it was valid when the window opened.
        // Only a pair that no longer passes goes back one by one.
        let look_changed = now.theme != s.theme || now.color_vision != s.color_vision;
        if look_changed && !self.restore_theme_pair(&s.theme, s.color_vision) {
            if now.theme != s.theme {
                self.select_theme(s.theme.clone());
                if theme_of(&self.world) != s.theme {
                    failed.push("colour theme");
                }
            }
            if now.color_vision != s.color_vision {
                self.select_color_vision(s.color_vision);
                if color_vision_of(&self.world) != s.color_vision {
                    failed.push("colour vision");
                }
            }
        }
        let view = |v: &SettingValues| {
            (v.ui_scale, v.line_width, v.antialias, v.ground_shadow, v.ambient_occlusion, v.show_gizmo_names)
        };
        let prefs = |v: &SettingValues| {
            (v.import_tool_holders, v.ai_offline_only, v.check_for_updates, v.regenerate_linked, v.viewport_toolbar.clone())
        };
        let (view_changed, prefs_changed) = (view(&now) != view(s), prefs(&now) != prefs(s));
        self.ui_scale = s.ui_scale;
        self.line_width = s.line_width;
        self.antialias = s.antialias;
        self.ground_shadow = s.ground_shadow;
        self.ambient_occlusion = s.ambient_occlusion;
        self.show_gizmo_names = s.show_gizmo_names;
        self.import_tool_holders = s.import_tool_holders;
        self.ai_chat.offline_only = s.ai_offline_only;
        self.check_for_updates = s.check_for_updates;
        self.regenerate_linked = s.regenerate_linked;
        if self.update_available.is_none() {
            self.update_available.clone_from(&snapshot.update_notice);
        }
        self.viewport_toolbar.clone_from(&s.viewport_toolbar);
        self.prefs_hold.cadmpeg.clone_from(&s.cadmpeg);
        self.restore_cadmpeg_file(snapshot);
        if prefs_changed {
            self.persist_prefs();
        }
        if view_changed {
            self.persist_view();
        }
        if !failed.is_empty() {
            let why = format!("settings put back without the {}: it no longer passes its check", failed.join(" and the "));
            self.refuse(ErrorScope::Setup, why);
        }
    }
}

/// The cadmpeg path of the window. Desktop only, as its setters are
/// (`state_prefs.rs`): a browser cannot start a program.
#[cfg(not(target_arch = "wasm32"))]
impl State {
    /// Write the held cadmpeg path; a refused write is noted in `failed`
    /// and, with `keep`, stays held.
    fn write_held_cadmpeg(&mut self, keep: bool, failed: &mut Vec<String>) {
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
    fn restore_cadmpeg_file(&mut self, snapshot: &SettingsSnapshot) {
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
    fn write_held_cadmpeg(&mut self, _keep: bool, _failed: &mut Vec<String>) {
        self.prefs_hold.cadmpeg = None;
    }
    pub(crate) fn commit_cadmpeg_draft(&mut self) -> Result<(), String> {
        self.prefs_hold.cadmpeg_draft = None;
        Ok(())
    }
    fn restore_cadmpeg_file(&mut self, snapshot: &SettingsSnapshot) {
        let _ = &snapshot.cadmpeg_file;
        self.prefs_hold.wrote_cadmpeg = false;
    }
}

impl prefs_window::Host for State {
    type Snapshot = SettingsSnapshot;

    fn window(&mut self) -> &mut prefs_window::State<SettingsSnapshot> {
        &mut self.settings
    }

    fn window_ref(&self) -> &prefs_window::State<SettingsSnapshot> {
        &self.settings
    }

    fn take_snapshot(&self) -> SettingsSnapshot {
        let cadmpeg_file = self.prefs_store.as_deref().and_then(|p| prefs::load(p).0.cadmpeg_path);
        SettingsSnapshot { values: self.setting_values(), update_notice: self.update_available.clone(), cadmpeg_file }
    }

    fn matches(&self, snapshot: &SettingsSnapshot) -> bool {
        self.setting_values() == *self.prefs_hold.base.as_ref().unwrap_or(&snapshot.values)
    }

    fn restore(&mut self, snapshot: &SettingsSnapshot) -> Result<(), String> {
        self.restore_settings(snapshot);
        Ok(())
    }

    /// OK and Apply write the held files first: a refused write keeps the
    /// window open and editable (the kit's draft check).
    fn confirm(&mut self) -> Result<(), String> {
        self.commit_cadmpeg_draft()?;
        self.write_held_prefs(true)?;
        // Every file is written: the path is the new snapshot's, not a
        // half-done Apply's.
        self.prefs_hold.wrote_cadmpeg = false;
        Ok(())
    }

    fn apply(&mut self) -> Result<(), String> {
        // The kit takes the new snapshot next; the base follows it.
        self.prefs_hold.base = None;
        *self.status = "settings applied".to_owned();
        Ok(())
    }

    fn keys_captured(&self) -> bool {
        self.prefs_hold.keys
    }

    fn closed(&mut self) {
        self.prefs_hold.keys = false;
        self.prefs_hold.cadmpeg_draft = None;
        self.prefs_hold.wrote_cadmpeg = false;
        self.prefs_hold.base = None;
        self.prefs_hold.seen = None;
        // A refused write is already named in the Issues card.
        let _ = self.write_held_prefs(false);
    }
}
