//! #6300 slice A (UI audit #6292 group A): a failure that the status line
//! used to explain now shows a state word ("... - see Issues"), and the
//! reason stands here, one entry for each area, until the same area works
//! again, the user dismisses the row, or a new document replaces it.
//! The map is bounded by the number of areas (a fixed set of keys).
//! Provenance: our own code; no HSMWorks material involved.

use crate::state::State;
use std::collections::BTreeMap;

#[cfg(test)]
#[path = "status_reasons_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "status_reasons_windows_tests.rs"]
mod windows_tests;

/// The reasons of failed actions, by area ("Open", "Save", "Export", ...).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusReasons {
    by_area: BTreeMap<&'static str, String>,
}

impl StatusReasons {
    /// The areas and their reasons, in the order of the area names.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.by_area.iter().map(|(a, r)| (*a, r.as_str()))
    }

    /// The reason of one area, if one stands.
    #[must_use]
    pub fn get(&self, area: &str) -> Option<&str> {
        self.by_area.get(area).map(String::as_str)
    }

    /// The areas that belong to the open document; they go with it. The
    /// others (MCP server, CLI link, panel setup, panel layout, ribbon,
    /// browser, machine and post files) belong to the window or the user:
    /// a new or opened document does not hide them.
    const DOCUMENT_AREAS: [&'static str; 8] =
        ["Open", "Save", "Export", "Drop", "Delete", "Deviate", "Post warning", "STEP import"];

    pub(crate) fn clear_document(&mut self) {
        self.by_area.retain(|area, _| !Self::DOCUMENT_AREAS.contains(area));
    }
}

/// The status line of a failure: the word, then where the reason is.
#[must_use]
pub(crate) fn word_line(word: &str) -> String {
    format!("{} - see Issues", word.trim_end_matches(['.', ':']))
}

impl State {
    /// A failed action: the status line says `word` and points at the
    /// Issues card; the reason (also logged) is the row of `area`.
    pub(crate) fn fail(&mut self, area: &'static str, word: &str, reason: impl Into<String>) {
        let reason = reason.into();
        diag_warn!("{area}: {reason}");
        *self.status = word_line(word);
        self.issues_view.reasons.by_area.insert(area, reason);
    }

    /// The same area worked: its row goes.
    pub(crate) fn clear_reason(&mut self, area: &str) {
        self.issues_view.reasons.by_area.remove(area);
    }

    /// A new or opened document starts without the failures of the old one.
    pub(crate) fn clear_reasons(&mut self) {
        self.issues_view.reasons.clear_document();
    }

    /// The user dismissed the row of `area` (Issues card).
    pub(crate) fn dismiss_reason(&mut self, area: &str) {
        self.clear_reason(area);
    }
}

impl State {
    /// The result of a write of the held settings (#6300): the files that
    /// were not kept are one row of the Issues card; the window gets the
    /// word and the refusals that name their own place.
    pub(crate) fn settings_write_result(&mut self, failed: &[String]) -> Result<(), String> {
        let (kept, others): (Vec<&String>, Vec<&String>) = failed.iter().partition(|w| w.starts_with("settings not kept"));
        if kept.is_empty() {
            self.clear_reason("Settings write");
        } else {
            let why = kept.iter().map(|w| w.as_str()).collect::<Vec<_>>().join("; ");
            self.fail("Settings write", "settings not kept", why);
        }
        let mut shown: Vec<String> = others.into_iter().cloned().collect();
        if !kept.is_empty() {
            shown.push(word_line("settings not kept"));
        }
        if shown.is_empty() { Ok(()) } else { Err(shown.join("; ")) }
    }
}

/// The area of the warnings that a post that wrote its file leaves.
const POST_WARNING: &str = "Post warning";

impl State {
    /// A post wrote its file with a warning (a program not judged, a
    /// non-blocking note): the status line says the word, the warning is
    /// a row of the Issues card (#6300).
    pub(crate) fn warn_post(&mut self, text: &str) {
        diag_warn!("post warning: {text}");
        let word = " - WARNING - see Issues";
        if !self.status.ends_with(word) {
            let line = format!("{}{word}", *self.status);
            *self.status = line;
        }
        let entry = self.issues_view.reasons.by_area.entry(POST_WARNING).or_default();
        if !entry.split("; ").any(|e| e == text) {
            if !entry.is_empty() {
                entry.push_str("; ");
            }
            entry.push_str(text);
        }
    }
}

#[cfg(test)]
impl StatusReasons {
    /// Every stored reason, joined: tests read the reasons of the Issues
    /// card here, never from the status line.
    pub(crate) fn text(&self) -> String {
        self.by_area.values().cloned().collect::<Vec<_>>().join(" | ")
    }
}

#[cfg(test)]
impl State {
    /// True when the area has a stored reason that the status line does not
    /// repeat: the line has the state word only.
    pub(crate) fn area_reason_off_bar(&self, area: &str) -> bool {
        self.issues_view.reasons.get(area).is_some_and(|r| !r.is_empty() && !self.status.contains(r))
    }

    /// True when `part` is in a stored reason (the Issues row) and the
    /// status line does not repeat it.
    pub(crate) fn reason_only_in_card(&self, part: &str) -> bool {
        self.issues_view.reasons.text().contains(part) && !self.status.contains(part)
    }
}
