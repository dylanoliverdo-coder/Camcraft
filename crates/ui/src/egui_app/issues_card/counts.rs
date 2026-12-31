//! The counts of the Issues card, for its tab and its pill.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
#[cfg(test)]
use crate::state::State;

/// The counts of each level: the pill's text and the tab's number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// Failed operations: blocked, post refused, or Failed (a stored
    /// generation failure, #4480). The Browser chip shows the first two as
    /// blocked and post refused, and Failed as its own "N failed" part.
    pub(crate) failed: usize,
    /// A standing "Post refused" window, its own item: it is not one more
    /// failed operation, and it is never left out of the pill.
    pub(crate) refused: usize,
    pub(crate) stale: usize,
    pub(crate) review: usize,
    pub(crate) notes: usize,
    /// The rows that stop the post (failed, refused or stale operations and
    /// the post's own refusals): the first count the user reads.
    pub(crate) stops: usize,
}

impl Counts {
    pub(crate) fn from_rows(rows: &[IssueRow]) -> Self {
        let mut c = Self::default();
        for r in rows.iter().filter(|r| !r.say.quiet) {
            c.stops += usize::from(r.say.stops);
            match r.level {
                Level::Failed if r.fix == Fix::ShowRefusal => c.refused += 1,
                Level::Failed => c.failed += 1,
                Level::Stale => c.stale += 1,
                Level::Review => c.review += 1,
                Level::Note => c.notes += 1,
            }
        }
        c
    }

    /// The counts of a fresh collect (tests; the pill reuses its own rows).
    #[cfg(test)]
    pub(crate) fn of(state: &State) -> Self {
        Self::from_rows(&super::rows::collect(state))
    }

    pub(crate) fn total(self) -> usize {
        self.failed + self.refused + self.stale + self.review + self.notes
    }

    /// "2 stop the post · 1 failed · 2 to review · 1 note", or empty with no
    /// issue. "failed" counts the failed actions that do not hold the post.
    pub(crate) fn text(self) -> String {
        let note = if self.notes == 1 { "note" } else { "notes" };
        let stops = if self.stops == 1 { "stops the post" } else { "stop the post" };
        let other = (self.failed + self.refused + self.stale).saturating_sub(self.stops);
        [(self.stops, stops), (other, "failed"), (self.review, "to review"), (self.notes, note)]
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, word)| format!("{n} {word}"))
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }
}
