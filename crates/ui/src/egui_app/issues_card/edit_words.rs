//! #6387 slice 2: the words of a stale operation row, one message for each
//! edit state that the post gate's verdict gives (`EditState`): a path to
//! regenerate, a check to rerun, an unresolved selection, and the typed heights that a
//! re-pick keeps. The reason stays in the Issues card only.
//! Provenance: our own wording over our own edit state; no HSMWorks material.

use camcraft_app::operation::{EditState, Height};

use super::rows::Fix;
use super::stale_reason_cache::StaleWords;

/// The lead sentence and the fix of a stale row. An unresolved selection
/// cannot regenerate: its fix opens the operation, where the geometry is
/// chosen again. Every other stale path regenerates.
pub(super) fn lead_and_fix(name: &str, words: &StaleWords) -> (String, Fix) {
    let kept = kept_sentence(&words.kept);
    match &words.state {
        EditState::UnresolvedSelection(_) => (
            format!("{name}: the geometry that you chose is gone: {}. Choose it again, then generate the path again.{kept}", words.why),
            Fix::Reselect(name.to_owned()),
        ),
        EditState::RerunCheck => (
            format!("{name}: only the earlier operations changed: {}. Its stock check is out of date. Generate it again to check the path against the new stock.{kept}", words.why),
            Fix::Regenerate(name.to_owned()),
        ),
        _ => (
            format!("{name} needs regenerate: {}. Generate it again to make the path current.{kept}", words.why),
            Fix::Regenerate(name.to_owned()),
        ),
    }
}

/// The title of a stale row: the operation and what changed.
pub(super) fn title(name: &str, words: &StaleWords) -> String {
    let why = words.why.trim_end_matches('.');
    match &words.state {
        EditState::UnresolvedSelection(_) => format!("{name}: the geometry that you chose is gone: {why}."),
        EditState::RerunCheck => format!("{name}: only the earlier operations changed: {why}."),
        _ => format!("{name}: {why}."),
    }
}

/// " Typed heights stay as set: Z 2 mm, Z 30 mm." - empty without one.
fn kept_sentence(kept: &[Height]) -> String {
    if kept.is_empty() {
        return String::new();
    }
    let list: Vec<String> = kept.iter().map(|h| format!("Z {} mm", (h.offset * 1000.0).round() / 1000.0)).collect();
    format!(" Typed heights stay as set: {}.", list.join(", "))
}
