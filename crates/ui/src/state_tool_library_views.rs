//! The small view types of the tool library window (#4337 the Recipes
//! tab's cache, #6300 the reasons that its pages hand to the Issues card).
//! Provenance: our own view state; no HSMWorks material involved.

use super::ToolLibraryView;

/// #4337: the Recipes tab's derived lines (surface speed and chip load of
/// each row), kept with their input: a still frame computes nothing (the
/// frame-cost rule, #2238); `computes` counts the misses.
/// #6137: `held_rows` is the rows' (rpm, feed) at the frame start, rebuilt only on a change.
#[derive(Clone, Debug, Default)]
pub struct RecipesView {
    pub derived: Option<(Vec<DerivedKey>, Vec<String>)>,
    pub computes: u64,
    pub held_rows: Vec<(f64, f64)>,
}

/// #4337: the input of the Recipes tab's derived line: the row (by its
/// material), the tool's diameter and flute count, the row's rpm and
/// feed, the display unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DerivedKey {
    pub material: Option<camcraft_app::tools::WorkMaterial>,
    pub diameter: f64,
    pub rpm: f64,
    pub feed: f64,
    pub flutes: Option<u32>,
    pub unit: camcraft_app::units::Unit,
}

/// #6300: one reason that a page of the tool library window no longer
/// prints. The page shows a state word; the Issues card shows this row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolReason {
    /// The row stays a failure (`true`) or is a warning to read (`false`).
    pub failed: bool,
    /// One word for the site that posted it: the key of the row's fix.
    pub site: &'static str,
    pub text: String,
}

/// The most reasons that one frame keeps (a convert preview can list one
/// for each tool; the rest is not kept).
pub const MAX_REASONS: usize = 64;

impl ToolLibraryView {
    /// A new frame starts: the pages post again what they draw. A page that
    /// is not drawn posts nothing, so no reason outlives its page.
    pub(crate) fn begin_reasons(&mut self) {
        self.reasons.clear();
    }

    /// A page posts a reason that it does not print (#6300).
    pub(crate) fn post_reason(&mut self, failed: bool, site: &'static str, text: String) {
        if self.reasons.len() < MAX_REASONS {
            self.reasons.push(ToolReason { failed, site, text });
        }
    }
}

impl crate::state::State {
    /// `post_reason` on the open window; nothing when it is closed.
    pub(crate) fn post_tool_reason(&mut self, failed: bool, site: &'static str, text: String) {
        if let Some(v) = self.tool_library.as_mut() {
            v.post_reason(failed, site, text);
        }
    }
}
