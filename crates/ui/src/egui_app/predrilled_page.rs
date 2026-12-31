//! The "Entry positions (pre-drilled)" group on the 2D Pocket page
//! (`Lead in / Lead out` tab, #1449): one header switch over
//! `links.approach.predrilled`, and inside it the "Pre-drilled only"
//! switch over `links.approach.predrilled_only`. Draws into the draft
//! params; the page's Apply commits them through `EditOperationParams`,
//! so undo puts the old value back. The generator owns the law: it
//! plunges only down a hole that it proved, and names every level that
//! keeps the asked entry - or, with "Pre-drilled only", refuses the
//! operation there by name.
//!
//! Provenance: our own UI over the general shop practice of a drilled
//! start hole for an end mill; no vendor material or text.

use egui::Ui;

use camcraft_app::links::Approach;
use camcraft_app::operation::REST_PREDRILLED;

use super::layout::{check_row, consequence, group_tip};

/// The group title, as the tab's structural tests find it.
pub(super) const PREDRILLED_GROUP: &str = "Entry positions (pre-drilled)";

/// The label of the "only" switch, as the tab's structural tests find it.
pub(super) const PREDRILLED_ONLY: &str = "Pre-drilled only";

const SWITCH_TIP: &str = "Plunge straight down a pre-drilled hole from an earlier drilling operation in this setup when the hole clears the tool to that level; other levels keep the Entry method above";

/// The header tip while "Pre-drilled only" is on: no fallback to the Entry.
const SWITCH_TIP_ONLY: &str = "Plunge straight down a pre-drilled hole from an earlier drilling operation in this setup when the hole clears the tool to that level; with Pre-drilled only on, a level that no such hole serves is refused";

/// What the group does while "Pre-drilled only" is off: the fallback.
pub(super) const FALLBACK_CONSEQUENCE: &str = "the tool goes straight down a hole that a drilling operation ahead of this pocket in its setup has made - only where the hole is wider than the tool with clearance and the stock shows it open to the level; every other level keeps the Entry above, named in the status";

/// What the group does while "Pre-drilled only" is on: no fallback.
const STRICT_ENTRY: &str = "the tool goes straight down a hole that a drilling operation ahead of this pocket in its setup has made - only where the hole is wider than the tool with clearance and the stock shows it open to the level";

const ONLY_TIP: &str = "Never enter material by the Entry method above: a level or a piece of the pocket that no proved pre-drilled hole serves stops the operation with a named refusal";

/// What "Pre-drilled only" does, said while it is on.
pub(super) const ONLY_CONSEQUENCE: &str = "the Entry above is never used: where no proved hole serves a level or a piece of the pocket, the operation is refused by name and no toolpath is made";

/// Draws the group. `rest` says that rest machining is on in the draft:
/// the two together are refused on Apply, and the group names it.
pub(super) fn predrilled_group(ui: &mut Ui, a: &mut Approach, rest: bool) {
    // Split borrow: the header switch owns `predrilled`, the body the rest.
    let Approach { predrilled, predrilled_only, .. } = a;
    // The fallback to the Entry is said only while "only" is off (#1449).
    let strict = *predrilled_only;
    let tip = if strict { SWITCH_TIP_ONLY } else { SWITCH_TIP };
    group_tip(ui, PREDRILLED_GROUP, Some(predrilled), tip, |ui| {
        consequence(ui, if strict { STRICT_ENTRY } else { FALLBACK_CONSEQUENCE });
        check_row(ui, PREDRILLED_ONLY, predrilled_only).on_hover_text(ONLY_TIP);
        if *predrilled_only {
            consequence(ui, ONLY_CONSEQUENCE);
        }
        if rest {
            consequence(ui, REST_PREDRILLED);
        }
    });
    // "Only" limits the group's entry: with the group off it is off too,
    // so Apply never meets the door's refusal of the switch alone.
    if !a.predrilled {
        a.predrilled_only = false;
    }
}
