//! The notes of a generated path, in two groups (coordinator, 23 Dec):
//! - a note to look at: the generator could not cut as asked, or cuts with
//!   another number than the page shows (`approach_page::entry_status_lines`),
//!   and each note whose text is not known here, because nobody can say that
//!   it is harmless;
//! - a quiet note: a report of a cut that went as asked ([`harmless`]).
//!
//! The first group counts in the status line and in the Issues pill. Both
//! stand in the opened Issues row and under the details of the operation page,
//! so no note of a path is out of the window.
//! Provenance: our own design; no vendor material.

use camcraft_app::model;
use camcraft_app::world::{Entity, World};

use crate::egui_app::approach_page::entry_status_lines;
use crate::path_notes_known::{harmless, held_pitch};

/// The lead of a line that is a note as the generator wrote it.
const NOTE: &str = "Note: ";

/// The lines of `notes` to look at and the quiet ones, each text once. `lost`:
/// the notes about uncut material, which the incomplete state names itself.
/// `typed` says if the user typed the pitch of the entry helix and of the
/// helix between levels: an automatic pitch that the generator holds is no
/// change of a number of the page, a typed one is.
fn split(notes: &[String], lost: &[String], typed: impl Fn() -> (bool, bool)) -> (Vec<String>, Vec<String>) {
    let (mut look, mut quiet): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for n in notes {
        if n.trim().is_empty() || lost.contains(n) {
            continue;
        }
        let known = entry_status_lines(std::slice::from_ref(n));
        let held_by_itself = |(entry, level): (bool, bool)| {
            let t = typed();
            !((entry && t.0) || (level && t.1))
        };
        let harmless = known.is_empty() && (harmless(n) || held_pitch(n).is_some_and(held_by_itself));
        let lines = if known.is_empty() { vec![format!("{NOTE}{n}")] } else { known };
        let to = if harmless { &mut quiet } else { &mut look };
        for line in lines {
            if !to.contains(&line) {
                to.push(line);
            }
        }
    }
    (look, quiet)
}

/// Each line of the path of the operation `e` for its page: the ones to look
/// at, then the quiet ones. The notes about uncut material are among them.
pub(crate) fn page_lines(w: &World, e: &Entity) -> Vec<String> {
    let (look, quiet) = model::with_toolpath(w, e, |tp| split(&tp.path.notes, &[], || typed_pitch(w, e))).unwrap_or_default();
    look.into_iter().chain(quiet).collect()
}

/// Whether the user typed the helix pitch of the entry (as a pitch or as an
/// angle) and of the way between levels. 0 is the automatic one.
fn typed_pitch(w: &World, e: &Entity) -> (bool, bool) {
    let op = model::operation_of(w, e);
    let Some(l) = op.as_ref().and_then(|o| o.params.links()) else { return (true, true) };
    (l.approach.helix_pitch > 0.0 || l.approach.helix_angle > 0.0, l.helix_pitch > 0.0)
}

/// [`split`] of the path of the operation `e`.
pub(crate) fn of(w: &World, e: &Entity) -> (Vec<String>, Vec<String>) {
    model::with_toolpath(w, e, |tp| split(&tp.path.notes, &tp.path.lost, || typed_pitch(w, e))).unwrap_or_default()
}

/// A line without its lead, as the end of a title.
pub(crate) fn plain(line: &str) -> &str {
    line.trim_start_matches("warning: ").trim_start_matches(NOTE).trim_end_matches('.')
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_known_harmless_note_is_quiet_and_an_unknown_or_a_changed_feed_asks_for_a_look() {
        let slow = "adaptive: the op feed 407 mm/min holds chip thinning for an optimal load of 15% of D; the Offset rings cut up to the full tool width, so they run at 288 mm/min".to_owned();
        let unknown = "words that no filter knows".to_owned();
        let known = "through holes run 1.500 mm past the part bottom (Break-through), the deepest to Z-16.500".to_owned();
        let lost = "a pocket was left uncut".to_owned();
        let notes = [slow.clone(), unknown.clone(), unknown.clone(), known.clone(), lost.clone()];
        let (look, quiet) = split(&notes, std::slice::from_ref(&lost), || (false, false));
        assert_eq!(look, vec![format!("warning: {slow}"), format!("Note: {unknown}")], "once, and not what another line has");
        assert_eq!(quiet, vec![format!("Note: {known}")]);
    }

    /// Coordinator, 23 Dec: a default Adaptive with our suggestion has no
    /// issues; a pitch that the user typed and the generator changed counts.
    #[test]
    fn a_held_helix_pitch_counts_only_when_the_user_typed_it() {
        let end = "so that the lap after the helix stays inside the load cap";
        let both = format!("adaptive: helix pitch held at 0.586 mm (it was 4.000 mm for the entry, 4.000 mm for a level change) {end}");
        let entry = format!("adaptive: entry helix pitch held at 0.586 mm (it was 4.000 mm) {end}");
        let level = format!("adaptive: level-change helix pitch held at 0.586 mm (it was 4.000 mm) {end}");
        let counts = |n: &String, typed: (bool, bool)| !split(std::slice::from_ref(n), &[], || typed).0.is_empty();
        for n in [&both, &entry, &level] {
            assert!(!counts(n, (false, false)), "automatic: {n}");
            assert!(counts(n, (true, true)), "typed: {n}");
            assert!(counts(&format!("{n}; a wall stands uncut"), (false, false)), "other words: {n}");
        }
        assert!(counts(&both, (true, false)) && counts(&both, (false, true)));
        assert!(!counts(&entry, (false, true)) && !counts(&level, (true, false)));
    }

    /// Main's note on a 3D Finish whose include limits nothing is a note that
    /// is not known to be harmless: it counts and says its whole text.
    #[test]
    fn the_note_of_a_finish_include_counts_and_keeps_its_words() {
        let note = camcraft_app::operation::FINISH_INCLUDE_NOTE.to_owned();
        let (look, quiet) = split(std::slice::from_ref(&note), &[], || (false, false));
        assert_eq!(look, vec![format!("Note: {note}")]);
        assert!(quiet.is_empty());
    }
}
