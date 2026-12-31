//! #6006: a blocked, post-refused or refused-generation operation page
//! prints no reason - the state word and a "See Issues" link only. The
//! reason is in the Issues card, once, and the link opens the card at the
//! operation. Provenance: our own tests; no HSMWorks material involved.

use super::super::pane_fold::{H, seeded};
use super::super::*;
use super::{REASON, refuse_contour};
use crate::egui_app::op_page;
use crate::operation_state::{OperationState, Word};

/// The deleted tool's reason, as the Issues row says it.
const GONE_WHY: &str = "Contour1's tool 'EM-0600-4FL' is gone";
/// The post refusal's count line.
const STOP: &str = "warnings stop the post";

fn open_page(h: &mut H) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
}

fn delete_the_tool(h: &mut H) {
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName("EM-0600-4FL".into()));
    h.run_steps(3);
}

fn state_of(h: &H) -> OperationState {
    let w = &h.state().state.world;
    OperationState::of(w, &model::find_by_name(w, "Contour1").expect("the seed's op"))
}

/// Open the card by its pill, as the user does. Since #5953 the pill's name
/// is its counts, not a fold title: the Issues card's own helper finds it
/// (#6175).
fn unfold_issues(h: &mut H) {
    super::super::issues_card::open_card(h);
    assert!(!h.state().dock.is_folded(&Tab::Issues));
}

fn painted_texts(h: &H) -> Vec<String> {
    super::super::structural::painted(h).into_iter().map(|(t, _)| t).collect()
}

fn issues_row(h: &H) -> String {
    crate::egui_app::issues_card::rows::collect(&h.state().state)
        .into_iter()
        .find(|r| r.operation() == Some("Contour1"))
        .map(|r| r.cause)
        .expect("the Issues card has the operation's row")
}

/// The Issues card is shut, the link is clicked: the card opens at the row.
fn link_opens_the_card(h: &mut H) {
    open_page(h);
    assert!(h.state().dock.is_folded(&Tab::Issues), "the card starts folded");
    h.state_mut().state.issues_view.selected = None;
    h.get_by_label_contains("See Issues").click();
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Issues), "the click opens the card");
    assert_eq!(h.state().state.issues_view.selected.as_deref(), Some("Contour1"));
}

#[test]
fn a_deleted_tool_page_paints_no_reason() {
    let mut h = seeded();
    open_page(&mut h);
    delete_the_tool(&mut h);
    assert_eq!(state_of(&h).word, Word::Blocked);
    unfold_issues(&mut h);
    let texts = painted_texts(&h);
    assert!(texts.iter().any(|t| t == "Refused"), "the word: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("See Issues")), "the link: {texts:?}");
    let carrying: Vec<&String> = texts.iter().filter(|t| t.contains(GONE_WHY)).collect();
    assert_eq!(carrying.len(), 1, "one place shows the reason: {carrying:?}");
    assert!(carrying[0].starts_with("Contour1: "), "it is the Issues row: {carrying:?}");
}

#[test]
fn a_deleted_tool_marks_the_row_and_the_page_blocked() {
    // Owner, 8 Dec: "the row should just say something is blocked. All the
    // actual error messages go into the Issues card." No reason on the row
    // (suffix, state word or hover, tooltip included), none in the band.
    let mut h = shell_harness();
    h.run();
    let marks = |st: &State| {
        let (rows, leaves) = panes::browser_rows(st);
        let ix = rows.iter().position(|r| r.label == "Contour1").expect("the op row stays visible");
        let (row, leaf) = (&rows[ix], &leaves[ix]);
        let sx = row.state.as_ref().expect("state column");
        let text = format!("{} {} {}", row.suffix, sx.word, sx.hover);
        (text, crate::egui_app::browser_kit::row_tip(row, leaf))
    };
    let word = |st: &State| model::find_by_name(&st.world, "Contour1").map(|e| OperationState::read(st, &e).word);
    assert_eq!(word(&h.state().state), Some(Word::PostRefused), "the seed is not blocked");
    delete_the_tool(&mut h);
    assert_eq!(word(&h.state().state), Some(Word::Blocked));
    let (text, tip) = marks(&h.state().state);
    assert!(text.contains("Refused"), "{text}");
    for shown in [&text, &tip] {
        assert!(!shown.contains("is gone") && !shown.contains("EM-0600-4FL"), "the row names no reason: {shown}");
    }
    assert!(h.query_by_label("Refused").is_some() && h.query_by_label_contains("is gone").is_none(), "the page names the block");
    assert!(issues_row(&h).contains("EM-0600-4FL"), "the reason is in the Issues card: {}", issues_row(&h));

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    let (text, _) = marks(&h.state().state);
    assert_eq!(word(&h.state().state), Some(Word::PostRefused), "the seed is refused by the post, not blocked: {text}");
    assert!(h.query_by_label_contains("Status: BLOCKED").is_none(), "undo clears the page");
}

#[test]
fn a_deleted_tool_status_text_has_no_reason() {
    let mut h = seeded();
    delete_the_tool(&mut h);
    let (line, _, details) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Refused"), "{line}");
    assert!(!line.contains(GONE_WHY) && details.iter().all(|d| !d.contains(GONE_WHY)), "{line} {details:?}");
}

#[test]
fn the_feeds_header_of_a_blocked_page_has_no_reason() {
    let mut h = seeded();
    delete_the_tool(&mut h);
    let os = state_of(&h);
    let warn = op_page::feeds_warn(Some(&os)).expect("a blocked page marks the Feeds group");
    assert!(!warn.contains("is gone") && !warn.contains(GONE_WHY), "{warn}");
    assert!(op_page::feeds_warn(None).is_none());
}

#[test]
fn a_deleted_tool_issues_row_still_carries_the_reason() {
    let mut h = seeded();
    delete_the_tool(&mut h);
    assert!(issues_row(&h).contains(GONE_WHY), "{}", issues_row(&h));
}

#[test]
fn see_issues_on_a_blocked_page_opens_the_card_at_the_operation() {
    let mut h = seeded();
    delete_the_tool(&mut h);
    link_opens_the_card(&mut h);
}

#[test]
fn a_refused_generation_status_text_has_no_reason() {
    let mut h = seeded();
    refuse_contour(&mut h);
    let (line, _, details) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Failed"), "{line}");
    assert!(!line.contains(REASON) && details.iter().all(|d| !d.contains(REASON)), "{line} {details:?}");
}

#[test]
fn a_refused_generation_page_shows_failed_and_see_issues_once() {
    let mut h = seeded();
    open_page(&mut h);
    refuse_contour(&mut h);
    unfold_issues(&mut h);
    let texts = painted_texts(&h);
    assert!(texts.iter().any(|t| t == "Failed"), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("See Issues")), "{texts:?}");
    let carrying: Vec<&String> = texts.iter().filter(|t| t.contains("the test refuses it")).collect();
    assert_eq!(carrying.len(), 1, "one place shows the reason: {carrying:?}");
}

#[test]
fn a_post_refused_page_has_no_refusal_line() {
    let mut h = seeded();
    open_page(&mut h);
    assert_eq!(state_of(&h).word, Word::PostRefused, "the seed is post refused");
    unfold_issues(&mut h);
    let texts = painted_texts(&h);
    assert!(texts.iter().any(|t| t == "Refused"), "the word: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("See Issues")), "the link: {texts:?}");
    let carrying: Vec<&String> = texts.iter().filter(|t| t.contains(STOP) || t.contains("post blocked")).collect();
    assert!(carrying.iter().all(|t| t.starts_with("Contour1") || t.starts_with("Last: Contour1")), "only the Issues row and the last command's line say it: {carrying:?}");
    let (line, _, details) = op_page::status_text(&h.state().state, "Contour1");
    assert!(!line.contains(STOP) && details.iter().all(|d| !d.contains(STOP)), "{line} {details:?}");
}

#[test]
fn a_post_refused_issues_row_still_carries_the_refusal() {
    let h = seeded();
    let line = state_of(&h).refusal_line().expect("the seed is refused");
    assert!(line.contains(STOP), "{line}");
    assert!(issues_row(&h).contains(&line), "{}", issues_row(&h));
}

#[test]
fn see_issues_on_a_post_refused_page_opens_the_card_at_the_operation() {
    let mut h = seeded();
    link_opens_the_card(&mut h);
}
