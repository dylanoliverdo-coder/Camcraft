//! #5955: the Issues card's rows for the two notices over the view: a
//! refused post's Details (Show refusal) and a failed import's notice
//! (Show details). OK ends a notice, never its row.
//! Gate map: covers ui::egui_app::issues_card (rows, fixes) and
//! ui::egui_app::import_failure.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use super::super::pane_fold::seeded;
use super::*;

#[test]
fn show_refusal_opens_the_refusal_details_again() {
    let mut h = seeded();
    refuse(&mut h, "Contour1: the tool collides with the fixture");
    open_card(&mut h);
    let line = "Nothing was written to out.nc; a program already there is unchanged.";
    assert!(h.query_by_label(line).is_none(), "the details wait for a click");
    let done = h.state().state.history.done_len();
    h.get_by_label("Show refusal").click();
    h.run_steps(3);
    assert!(h.query_by_label(line).is_some(), "Show refusal opens the Post refused details");
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(h.query_by_label(line).is_none(), "OK closes them");
    assert!(h.state().state.post_refusal.is_some(), "showing it does not lift it");
    assert_eq!(h.state().state.history.done_len(), done, "showing a notice is no command");
}

#[test]
fn a_failed_import_is_a_failed_row_and_show_details_opens_its_notice() {
    let mut h = seeded();
    *h.state_mut().state.import_failure_mut() = Some(crate::egui_app::import_failure::ImportFailure::new(
        "bracket.step".to_owned(),
        "the file has no solid.".to_owned(),
    ));
    h.run_steps(2);
    let row = rows_of(&h).into_iter().find(|r| r.fix == Fix::ShowImportFailure).expect("the failure is a row");
    assert_eq!(row.level, Level::Failed, "a failed import is a failure");
    assert_eq!(row.subject(), Some("Import"), "the row's subject field says Import");
    // #6185: label, subject, level word and the 16-hex hash of the whole cause.
    let key = row.key();
    let want = format!("Show details:Import:{}:", Level::Failed.word());
    assert!(key.starts_with(&want) && key.len() == want.len() + 16, "its open state keeps to the import: {key}");
    assert_eq!(row.cause, "Import of bracket.step failed: the file has no solid. The document is unchanged.");
    // The notice stands first; OK ends it, never the row.
    assert!(h.query_by_label("the file has no solid.").is_some(), "the notice shows its reason");
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(h.query_by_label("the file has no solid.").is_none(), "OK closes the notice");
    assert!(rows_of(&h).iter().any(|r| r.fix == Fix::ShowImportFailure), "the row stays");
    open_card(&mut h);
    h.get_by_label("Show details").click();
    h.run_steps(3);
    assert!(h.query_by_label("the file has no solid.").is_some(), "Show details opens the notice again");
}
