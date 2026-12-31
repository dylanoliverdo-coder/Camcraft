//! #8281: the standing notice of the last anchored origin a command
//! carried ("G54 moved with the stock from X.. to X.."). The status line
//! says it too, but the next write of the status (an agent's next call, a
//! click) replaces it within a frame; this notice keeps the words, on
//! their own, until the person closes its toast or a later move replaces
//! it. Each document (tab) keeps its own notice and shows it again when
//! the tab is switched back to.
//! Provenance: our own code.

use std::sync::atomic::{AtomicU64, Ordering};

/// The serial of the next tell, across every document of the app: the
/// toast remembers a closed notice by its serial alone, so one tab's
/// closed notice must never share a serial with another tab's (r6).
static NEXT_SERIAL: AtomicU64 = AtomicU64::new(1);

/// The words of the last origin move, and a serial unique across the app
/// at each tell, so the same words told again show again after a close.
#[derive(Default)]
pub struct OriginNotice {
    text: String,
    serial: u64,
}

impl OriginNotice {
    /// The notes of one command (each origin it carried or left behind),
    /// joined by "; "; nothing to tell keeps the standing notice.
    pub fn tell(&mut self, notes: &[String]) {
        if notes.is_empty() {
            return;
        }
        self.text = notes.join("; ");
        self.serial = NEXT_SERIAL.fetch_add(1, Ordering::Relaxed);
    }

    /// The words shown, empty when there is no notice.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The serial of the last tell: unique across the app's documents, 0
    /// before the first.
    #[must_use]
    pub fn serial(&self) -> u64 {
        self.serial
    }
}
