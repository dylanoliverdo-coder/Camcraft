//! #5957: a row of the Settings window, as the kit's settings search sees
//! it. The kit's Preferences window searches what its pages draw: a row
//! is found by its label or its help, kept and outlined while the search
//! shows it, and scrolled to when Enter opens it. Our rows keep their own
//! drawing (the form seam) until the pages move onto the kit's rows; this
//! gate gives each one the kit's search behaviour, through the kit's public
//! `settings_search` calls, in the order the kit's own blocks make them.
//! Provenance: our own adapter over SolidCraft's public `settings_search`
//! API (MIT OR Apache-2.0 at the pinned rev; decision 655).

use egui::{Rect, Ui};
use solidcraft_ui_kit::settings_search as search;

/// Draw `add` as the row `label` (with its `help`): hidden while a search
/// runs and the row does not match, a search result when it does.
pub(crate) fn row<R>(ui: &mut Ui, label: &str, help: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    let Some(gate) = search::block_gate(ui, label, help) else {
        let (out, rect) = drawn(ui, add);
        // After a search opened this row, scroll to it and outline it.
        search::follow(ui, label, rect);
        return out;
    };
    let before = search::hits(ui);
    if !gate.show {
        let out = search::run_hidden(ui, label, add);
        search::block_finish(ui, &gate, false, before);
        return out;
    }
    if gate.matched {
        search::reveal(ui);
    }
    let stops = search::nav_len(ui);
    let (out, rect) = drawn(ui, add);
    if search::nav_len(ui) == stops {
        search::remember_matched(ui, label, help, rect);
    }
    search::block_finish(ui, &gate, true, before);
    out
}

/// The label column of a kit block (`settings_block_hint`), in points.
const BLOCK_LABEL_W: f32 = 200.0;

/// #5957 part 2: a page row on the kit's own block: the label and the help
/// on the left, the control on the right, searched and followed by the kit.
/// The kit's `checkbox` with an empty label takes this row's label as its
/// name.
pub(crate) fn block<R>(ui: &mut Ui, label: &str, help: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    solidcraft_ui_kit::settings_block_hint(ui, label, help, BLOCK_LABEL_W, add)
}

fn drawn<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    let r = ui.scope(add);
    (r.inner, r.response.rect)
}
