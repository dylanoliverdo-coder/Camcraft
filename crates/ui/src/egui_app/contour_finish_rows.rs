//! #4310: the finish controls of a 2D Contour - the finish sequence on
//! the Passes tab and the finish feed override on the Feeds tab. Each
//! row edits the page draft only; Apply sends the draft through
//! `EditOperationParams`, where the core refuses a bad value by name.
//! Split from `mill2d_page.rs` (the 400-line law).
//!
//! Provenance: our own UI over `camcraft_app::machining2d::ContourFinish`
//! (#4204, #4303); no vendor material or text.

use camcraft_app::machining2d::{ContourFinish, MAX_CONTOUR_SPRING_PASSES, MAX_FINISH_PASSES};

use super::fields::*;

/// The switch of the finish sequence, and its fields while it is on.
/// Off holds no record, so the fields are not drawn. On starts from
/// [`ContourFinish::DEFAULT`]. Drawing writes nothing: the draft changes
/// only when the operator moves a control.
pub(super) fn passes_rows(ui: &mut Ui, u: Unit, finish: &mut Option<ContourFinish>) {
    let mut on = finish.is_some();
    check_row(ui, "Finish in this operation", &mut on);
    if on != finish.is_some() {
        *finish = on.then_some(ContourFinish::DEFAULT);
    }
    hint(ui, "after the rough pass, cut the finish allowance in finishing passes, then repeat the last pass as spring passes");
    if let Some(f) = finish {
        prop_row(ui, "Finish allowance", |ui| num(ui, u, &mut f.allowance));
        prop_row(ui, "Finishing passes", |ui| int_range_row(ui, &mut f.passes, 1..=MAX_FINISH_PASSES));
        prop_row(ui, "Spring passes", |ui| int_range_row(ui, &mut f.spring_passes, 0..=MAX_CONTOUR_SPRING_PASSES));
    }
}

/// The finish feed override. On copies `feed`, the Feed of the draft at
/// that moment; the copy does not follow a later Feed edit. Off clears
/// the override, and the finishing passes take the Feed again. The row
/// does not depend on the finish sequence: an override stays in the
/// operation while the sequence is off, where it changes no cut.
pub(super) fn feed_rows(ui: &mut Ui, u: Unit, feed: f64, finish_feed: &mut Option<f64>) {
    let mut on = finish_feed.is_some();
    // The box stands in the column of the fields, with its words behind it: they are wider than the label column.
    let help = "Off: the finishing and spring passes use Feed. On: they use Finish feed. No effect while \"Finish in this operation\" is off.";
    prop_row(ui, "", |ui| super::layout::checkbox(ui, &mut on, "Override finish feed").on_hover_text(help));
    if on != finish_feed.is_some() {
        *finish_feed = on.then_some(feed);
    }
    if let Some(f) = finish_feed {
        prop_row(ui, "Finish feed", |ui| num_feed(ui, u, f));
    }
}
