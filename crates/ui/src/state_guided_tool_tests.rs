//! #6300 slice D: a refused Finish of the New tool guide says the word in
//! the window; the reason is the row "Guided tool" of the Issues card.
//! Provenance: our own tests over our own guide state.
//! Gate map: covers ui::state_guided_tool.

use super::*;
use camcraft_app::commands::AddTool;

#[test]
fn a_refused_finish_is_a_word_in_the_window_and_a_row_in_the_card() {
    let mut state = State::new();
    let mut guide = GuidedTool::new(&state);
    guide.step = Step::Review;
    guide.draft.name = "Dup6300".into();
    // Review passes for this name ...
    let input = guide.input(&state);
    let review = input.command(&state).map(|c| Review { number: c.number(), holder: None, note: None, warning: None });
    guide.checked = Some((input, review.map_err(|e| e.to_string())));
    // ... then the name is taken without a document bump: the add is refused.
    let taken = AddTool::with_holder(&state.world, "Dup6300", guide.draft.to_tool(), HolderPick::MachineDefault).expect("first add");
    state.history.execute(&state.world, taken);
    state.guided_tool = Some(guide);
    state.finish_guided_tool();
    let window = state.guided_tool.as_ref().and_then(|g| g.finish_error.clone()).expect("the window keeps open with a word");
    let reason = state.issues_view.reasons.get("Guided tool").unwrap_or_default().to_owned();
    assert!(reason.contains("Dup6300"), "the reason is in the Issues store: {reason:?}");
    assert!(window.contains("see Issues") && !window.contains(&reason), "{window}");
    assert!(!state.status.contains(&reason), "{}", *state.status);
}

#[test]
fn a_finish_that_works_removes_the_row() {
    let mut state = State::new();
    state.fail("Guided tool", "tool not added", "old reason");
    let mut guide = GuidedTool::new(&state);
    guide.step = Step::Review;
    guide.draft.name = "Fine6300".into();
    let input = guide.input(&state);
    let review = input.command(&state).map(|c| Review { number: c.number(), holder: None, note: None, warning: None });
    guide.checked = Some((input, review.map_err(|e| e.to_string())));
    state.guided_tool = Some(guide);
    state.finish_guided_tool();
    assert!(state.issues_view.reasons.get("Guided tool").is_none(), "the area worked: its row goes");
}
