//! The viewer's colour-vision remap (M13.4), a user preference since
//! #877, like the theme.
//!
//! A deficiency belongs to the person at the screen, not to the part, so
//! no project file carries the mode, opening a document leaves it as it
//! was, and a pick is not an undoable edit of the document. Since #6893
//! it lives in the session's `app::prefs::SessionPrefs`, never in a
//! document world; the shell reads it there every frame, and `app::prefs`
//! keeps the choice per user across restarts. What a mode MEANS on screen (the
//! remapped verdict, toolpath and selection colours) is the ui's
//! resolution - app cannot name a colour type - so this seam owns only
//! the reference.
//! Provenance: our own design, specced from ROADMAP M13.4 and issues #877, #6893.

use crate::prefs::SessionPrefs;
use crate::schema::ColorVision;

/// The remap in force for the session (a fresh session is `Off`),
/// exactly like `theme_of`.
#[must_use]
pub fn color_vision_of(session: &SessionPrefs) -> ColorVision {
    session.color_vision
}

/// Change the session's remap: a pick that passed the ui's colour-vision
/// gate, or the stored preference at startup. Every reader goes through
/// `color_vision_of`.
pub fn color_vision_set(session: &mut SessionPrefs, next: ColorVision) {
    session.color_vision = next;
}
