//! #6385: two setups that post the same work offset show one warning row in
//! the Issues card. The row is a warning, not a refusal: it names both
//! setups and the offset, and it blocks neither Generate nor the post.
//! Gate map: covers ui::egui_app::issues_card (same_offset, rows).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use super::*;

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn two_setups() -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    state
}

/// The rows that name two or more setups: found by the setup names, not by
/// the text under test.
fn same_offset(state: &State) -> Vec<rows::IssueRow> {
    rows::collect(state)
        .into_iter()
        .filter(|r| r.cause.contains("Setup1") && r.cause.contains("both post"))
        .collect()
}

/// Two setups that both post G54 get one warning that names both and the
/// offset. The row is not a failure, so nothing is blocked.
#[test]
fn two_setups_with_the_same_work_offset_get_one_warning() {
    let state = two_setups();
    let found = same_offset(&state);
    assert_eq!(found.len(), 1, "{found:?}");
    let cause = &found[0].cause;
    assert!(cause.contains("Setup1") && cause.contains("Setup2"), "names both setups: {cause}");
    assert!(cause.contains("G54"), "names the offset: {cause}");
    assert_eq!(found[0].level, Level::Review, "a warning, not a failure");
    assert_eq!(found[0].fix, Fix::ChooseOffset("Setup2".into()), "the fix is the offset picker of the later setup");
    let counts = Counts::from_rows(&rows::collect(&state));
    assert_eq!(counts.failed, 0, "the warning blocks no Generate and no post");
}

/// Two setups with different work offsets show no warning, and the warning
/// goes again when one setup moves to a different offset.
#[test]
fn different_work_offsets_show_no_warning() {
    let mut state = two_setups();
    assert_eq!(same_offset(&state).len(), 1);
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(1) });
    assert!(same_offset(&state).is_empty(), "G54 and G55 differ: {:?}", same_offset(&state));
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(0) });
    assert_eq!(same_offset(&state).len(), 1, "both on G54 again");
}

/// One setup, or a document without a setup, has nothing to clash with.
#[test]
fn one_setup_shows_no_warning() {
    let mut state = State::new();
    assert!(same_offset(&state).is_empty());
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    assert!(same_offset(&state).is_empty());
}

/// A third setup on its own offset is not named in the warning.
#[test]
fn only_the_clashing_setups_are_named() {
    let mut state = two_setups();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup3".into(), slot: Some(2) });
    let found = same_offset(&state);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(!found[0].cause.contains("Setup3"), "{}", found[0].cause);
}

/// Three setups on one offset give one row that lists all three.
#[test]
fn three_setups_on_one_offset_are_listed_in_one_row() {
    let mut state = two_setups();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let found = rows::collect(&state).into_iter().filter(|r| r.cause.contains("both post")).collect::<Vec<_>>();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].cause.starts_with("Setup1, Setup2 and Setup3 both post work offset G54."), "{}", found[0].cause);
    assert_eq!(found[0].fix, Fix::ChooseOffset("Setup3".into()));
}

/// A post that names no offsets (a datum-number control) gives "work offset
/// 1", not "work offset work offset 1".
#[test]
fn a_table_that_names_no_offsets_says_the_number_once() {
    use camcraft_app::post::work_offset::WorkOffsets;
    use crate::egui_app::issues_card::same_offset::phrase_in;
    let none = WorkOffsets { indexed: false, max: 6, names: vec![String::new(); 6] };
    assert_eq!(phrase_in(&none, 1), "work offset 1");
    let short = WorkOffsets { indexed: false, max: 6, names: Vec::new() };
    assert_eq!(phrase_in(&short, 3), "work offset 3", "a table shorter than the pick");
    let named = WorkOffsets { indexed: false, max: 6, names: vec!["G54".into()] };
    assert_eq!(phrase_in(&named, 1), "work offset G54");
}

/// The same on the real row, with a post whose words are presets.
#[test]
fn a_preset_post_words_the_offset_once() {
    let mut state = State::new();
    run(&mut state, CommandKind::SelectPostNamed("Heidenhain Klartext".into()));
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let found = same_offset(&state);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].cause.starts_with("Setup1 and Setup2 both post work offset preset 1."), "{}", found[0].cause);
}

/// A deleted setup takes its warning with it, and undo brings it back.
#[test]
fn deleting_a_clashing_setup_and_undo_move_the_row() {
    let mut state = two_setups();
    assert_eq!(same_offset(&state).len(), 1);
    run(&mut state, CommandKind::DeleteSetup("Setup2".into()));
    assert!(same_offset(&state).is_empty(), "one setup is left");
    run(&mut state, CommandKind::Undo);
    assert_eq!(same_offset(&state).len(), 1, "the setup is back");
}

/// The fix button opens the WCS page of the named setup, where the offset
/// picker is, and makes that setup the active one.
#[test]
fn the_fix_opens_the_offset_picker_of_the_later_setup() {
    let mut state = two_setups();
    run(&mut state, CommandKind::ActivateSetup(Some("Setup1".into())));
    crate::egui_app::issues_card::apply(&mut state, Fix::ChooseOffset("Setup2".into()));
    state.drain_actions();
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup2"));
    assert_eq!(state.ui_target, crate::state::UiTarget::Wcs);
}
