//! #6300 slice D: a refused Finish of the New setup guide says the word in
//! the window; the reason is the row "Guided setup" of the Issues card.
//! Provenance: our own tests over our own guide state.
//! Gate map: covers ui::state_guided_setup.

use super::*;

#[test]
fn a_refused_finish_is_a_word_in_the_window_and_a_row_in_the_card() {
    let mut state = State::new();
    let machines = Vec::new();
    let mut guide = GuidedSetup::new(&state, machines);
    guide.step = Step::Review;
    guide.name = Some("Dup6300".into());
    let check = guide.check(&state);
    guide.checked = Some((check, Ok("ready".into())));
    // The name is taken after the check, without a document bump.
    let taken = camcraft_app::commands::CreateSetup::new(&state.world, Some("Dup6300"), None).expect("first setup");
    state.history.execute(&state.world, taken);
    state.setups_ui.guide = Some(guide);
    state.finish_guided_setup();
    let window = state.setups_ui.guide.as_ref().and_then(|g| g.finish_error.clone()).expect("the window stays open with a word");
    let reason = state.issues_view.reasons.get("Guided setup").unwrap_or_default().to_owned();
    assert!(!reason.is_empty(), "the reason is in the Issues store");
    assert!(window.contains("see Issues") && !window.contains(&reason), "{window}");
    assert!(!state.status.contains(&reason), "{}", *state.status);
}

#[test]
fn a_finish_that_works_removes_the_row() {
    let mut state = State::new();
    state.fail("Guided setup", "Setup not created", "old reason");
    let mut guide = GuidedSetup::new(&state, Vec::new());
    guide.step = Step::Review;
    let check = guide.check(&state);
    guide.checked = Some((check, Ok("ready".into())));
    state.setups_ui.guide = Some(guide);
    state.finish_guided_setup();
    assert!(state.setups_ui.guide.as_ref().is_none_or(|g| g.finish_error.is_none()), "the finish worked");
    assert!(state.issues_view.reasons.get("Guided setup").is_none(), "the area worked: its row goes");
}
