//! The theme in force (M6.1 C), a user preference since #877.
//!
//! The theme belongs to the person at the screen, not to the part: no
//! project file carries it, opening or starting a document never
//! changes it, and a pick is not an undoable edit of the document. Since
//! #6893 it lives in the session's `app::prefs::SessionPrefs`, never in
//! a document world; the shell reads it there every frame, and
//! `app::prefs` keeps the choice per user across restarts. What the choice MEANS on
//! screen is the ui's resolution - the token tables and the JSON parser
//! live there (layering: app cannot name an egui type) - so this seam
//! owns the reference and its existence law.
//! Provenance: our own design, specced from ROADMAP M6.1 and issues #877, #6893.

use crate::prefs::SessionPrefs;
use crate::schema::ThemeRef;

/// The built-in themes, addressed by name. The ui seam maps each name
/// to its token table; this list is what a `Named` reference and a
/// preferences file's `{"named": ...}` are checked against.
pub const BUILTINS: [&str; 2] = ["dark", "light"];

/// The other built-in themes, by name, as the surface installs them once
/// per process (#5964: the SolidCraft kit's themes; app cannot see the
/// kit, so the ui hands over the ids it lists). None before the install.
static INSTALLED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Install the surface's other built-in theme names, once per process; a
/// later call finds them installed and does nothing.
pub fn install_builtins(names: impl FnOnce() -> Vec<String>) {
    INSTALLED.get_or_init(names);
}

/// Whether `name` is a built-in theme: one of [`BUILTINS`], or a name the
/// surface installed.
#[must_use]
pub fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name) || INSTALLED.get().is_some_and(|names| names.iter().any(|n| n == name))
}

/// The theme in force for the session (a fresh session wears the default).
#[must_use]
pub fn theme_of(session: &SessionPrefs) -> ThemeRef {
    session.theme.clone()
}

/// Change the session's theme: a pick that passed [`check_theme`], or the
/// stored preference at startup. Every reader goes through `theme_of`.
pub fn theme_set(session: &mut SessionPrefs, next: &ThemeRef) {
    session.theme = next.clone();
}

/// The cheap existence law for a pick. A `File` reference must exist as
/// a file right now - the full parse is the surface's pre-step (it holds
/// the parser), so a corrupt theme is refused before it is ever set. A
/// `Named` reference must be a real built-in.
pub fn check_theme(next: &ThemeRef) -> Result<(), String> {
    match next {
        ThemeRef::File(path) => {
            let meta = std::fs::metadata(path).map_err(|e| format!("theme file {path}: {e}"))?;
            if !meta.is_file() {
                return Err(format!("theme file {path}: not a file"));
            }
        }
        ThemeRef::Named(name) => {
            if !is_builtin(name) {
                return Err(format!("built-in theme {name} is not one of {} or the installed themes", BUILTINS.join(", ")));
            }
        }
        ThemeRef::Dark => {}
    }
    Ok(())
}
