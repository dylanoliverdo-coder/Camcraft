//! The load note for a machine with a spindle and no highest speed (#9770).
//! Before #9770 a machine file loaded by its path lost a limit that was not
//! a number, and a project saved then holds the machine with no limit. The
//! project cannot tell that machine from one whose file states no limit, so
//! the open names each: the speed check judges nothing against it.
//!
//! Provenance: our own persistence contract (the #342 load-note channel, as
//! `swing_note`); no vendor material consulted.

use super::ProjectFile;

/// One note for each embedded machine that states a spindle and no highest
/// speed for it.
pub(super) fn notes(file: &ProjectFile) -> Vec<String> {
    super::swing_note::embedded_machines(file)
        .into_iter()
        .filter(|(_, m)| m.spindles.is_some() && m.spindle_max.is_none())
        .map(|(owner, m)| {
            format!(
                "{owner}'s machine {} has no highest spindle speed: no program is checked against one - \
                 look at the spindle limits in the machine file, then load the machine again",
                m.model
            )
        })
        .collect()
}
