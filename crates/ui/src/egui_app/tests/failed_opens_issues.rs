//! #5887: a failed generation is told once, in the Issues card. The card
//! opens at the operation's row; the Properties band and the status bar do
//! not repeat the reason; the Browser's failed row wears the error mark and
//! its "Show in Issues" action opens the card at that row (#5952).
//! Gate map: covers ui::egui_app::issues_card, ui::egui_app::tree_state,
//! ui::egui_app::workspace (settle), ui::gen_worker (land_generation).
//! Provenance: our own tests; no HSMWorks material involved.

use super::pane_fold::{seeded, H};
use super::*;
use crate::egui_app::tree_state::Tone;

mod blocked;
// #6123: one post hold for every surface, computed once per change.
mod post_hold;

const REASON: &str = "Contour1: the test refuses it";

/// Contour1's generation is refused, through a channel the test holds.
fn refuse_contour(h: &mut H) {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining(REASON.into());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
}

fn contour_word(h: &H) -> crate::egui_app::tree_state::RowState {
    let (rows, _) = panes::browser_rows(&h.state().state);
    rows.into_iter().find(|r| r.label == "Contour1").and_then(|r| r.state).expect("the op row has its state column")
}

#[test]
fn a_failed_generation_opens_the_issues_card_at_its_row() {
    let mut h = seeded();
    assert!(h.state().dock.is_folded(&Tab::Issues), "the card starts folded");
    refuse_contour(&mut h);
    assert!(!h.state().dock.is_folded(&Tab::Issues), "the failure opens the card");
    assert_eq!(h.state().state.issues_view.selected.as_deref(), Some("Contour1"));
    let row = crate::egui_app::issues_card::rows::collect(&h.state().state)
        .into_iter()
        .find(|r| r.operation() == Some("Contour1"))
        .expect("the failed row");
    assert!(row.cause.contains(REASON), "the Issues card has the reason: {}", row.cause);
}

#[test]
fn the_properties_band_and_the_bar_do_not_repeat_the_reason() {
    let mut h = seeded();
    refuse_contour(&mut h);
    let (line, _, details) = crate::egui_app::op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Failed"), "the band still names the state: {line}");
    assert!(!line.contains(REASON) && details.iter().all(|d| !d.contains(REASON)), "{line} {details:?}");
    let bar = &h.state().state.status;
    assert!(!bar.contains(REASON) && !bar.starts_with("generate failed"), "{bar}");
    assert!(bar.contains("see Issues"), "{bar}");
}

#[test]
fn a_failure_that_is_not_stored_keeps_its_text_on_the_bar() {
    // An operation that is not there has no row to read: the bar keeps the reason.
    let mut h = seeded();
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Gone", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining("Gone: refused".into());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
    assert!(h.state().state.status.contains("Gone: refused"), "{}", h.state().state.status);
    assert!(h.state().state.issues_view.selected.is_none());
}

#[test]
fn the_browser_failed_word_wears_the_refusal_ink() {
    // #5952: the kit row wears the kit's error mark for the refusal; the
    // word is the row's accessible value.
    let mut h = seeded();
    refuse_contour(&mut h);
    let st = contour_word(&h);
    assert_eq!(st.word, "failed");
    assert_eq!(st.tone, Tone::Refused);
    assert_eq!(crate::egui_app::browser_kit::status_of(st.tone), Some(solidcraft_ui_kit::Status::Error));
    assert_eq!(h.get_by_label("Browser: Contour1").value().as_deref(), Some("failed"));
}

#[test]
fn a_click_on_the_failed_word_opens_the_card_at_its_row() {
    let mut h = seeded();
    refuse_contour(&mut h);
    // The card is closed again by the user, then the word brings it back.
    assert!(h.state_mut().dock.fold(&Tab::Issues));
    h.run_steps(3);
    assert!(h.state().dock.is_folded(&Tab::Issues));
    h.state_mut().state.issues_view.selected = None;
    h.get_by_label("Show Contour1 in Issues").click();
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Issues), "the click opens the card");
    assert_eq!(h.state().state.issues_view.selected.as_deref(), Some("Contour1"));
}

#[test]
fn no_painted_text_but_the_issues_card_carries_the_reason() {
    let mut h = seeded();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    refuse_contour(&mut h);
    h.run_steps(3);
    let texts: Vec<String> = super::structural::painted(&h).into_iter().map(|(t, _)| t).collect();
    let carrying: Vec<&String> = texts.iter().filter(|t| t.contains("the test refuses it")).collect();
    // The Issues card's row is the one place; the Properties page and the bar say none.
    // The kit's card paints it in its summary and, opened, in its details.
    assert!(!carrying.is_empty(), "the Issues card shows the reason: {texts:?}");
    assert!(carrying.iter().all(|t| t.starts_with("Contour1 failed")), "only the Issues row: {carrying:?}");
    assert!(texts.iter().any(|t| t.contains("see Issues")), "the bar points there: {texts:?}");
}

#[test]
fn a_failure_reveal_keeps_the_focus_of_a_text_field() {
    let mut h = seeded();
    // The ribbon search field holds the focus, as in the user's typing.
    h.key_press(egui::Key::S);
    h.run_steps(3);
    let held = h.ctx.memory(|m| m.focused()).expect("the search field has the focus");
    refuse_contour(&mut h);
    assert!(!h.state().dock.is_folded(&Tab::Issues), "the card opened");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(held), "the reveal took no focus");
}

#[test]
fn the_browser_row_tooltip_carries_no_reason() {
    // Owner, 7 Dec: failure texts are told in the Issues card only. The
    // failed row's tooltip and accessible value say "failed", not why.
    let mut h = seeded();
    refuse_contour(&mut h);
    let (rows, leaves) = panes::browser_rows(&h.state().state);
    let ix = rows.iter().position(|r| r.label == "Contour1").expect("the op row");
    let (row, leaf) = (&rows[ix], &leaves[ix]);
    let tip = crate::egui_app::browser_kit::row_tip(row, leaf);
    assert!(tip.starts_with("failed"), "{tip}");
    assert!(!tip.contains("the test refuses it"), "the reason left the row: {tip}");
    let value = h.get_by_label("Browser: Contour1").value();
    assert_eq!(value.as_deref(), Some("failed"));
}
