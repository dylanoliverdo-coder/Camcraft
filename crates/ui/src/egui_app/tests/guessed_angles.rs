//! #9469: a spot drill of a tool table with no clear point angle lands with
//! a guess of 120 degrees. The window warns in the Issues card, by name,
//! until the angle is set or the row is dismissed.
//! Provenance: our own tests over made-up tool tables.
//!
//! Gate map: covers ui::guessed_angles, ui::state (state_tool_library),
//! ui::egui_app::issues_card (status_reasons).

use super::*;
use crate::egui_app::issues_card::rows::{self, Level};
use camcraft_app::commands::{ChangeTool, RenameTool};
use egui_kittest::kittest::NodeT;

fn import(state: &mut State, tag: &str, names: &[&str]) {
    let dir = std::env::temp_dir().join(format!("camcraft-guessed-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("make the test folder");
    let csv = dir.join("table.csv");
    let mut text = String::from("Mill Tool Table,2026-11-18 - v1,This must be the first row - do not edit\r\n\
Tool number,Description,Z offset,Diameter,Z offset wear,Diameter wear,Max RPM\r\n");
    for name in names {
        let number = 1 + camcraft_app::tool_numbers::numbers(&state.world).expect("numbers").iter().map(|(_, n)| *n).max().unwrap_or(0) as usize
            + names.iter().position(|n| n == name).expect("its place");
        text += &format!("{number},{name},0.0,12.0,0.0,0.0,0.0\r\n");
    }
    std::fs::write(&csv, text).expect("write csv");
    state.import_tool_library_from(&csv);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The warning rows of the Issues card.
fn warnings(state: &State) -> Vec<String> {
    rows::collect(state).into_iter().filter(|r| r.cause.contains("is a guess")).inspect(|r| assert_eq!(r.level, Level::Review)).map(|r| r.cause).collect()
}

fn set_angle(state: &mut State, name: &str, angle: f64) {
    let e = model::find_by_name(&state.world, name).expect("the tool");
    let mut tool = model::tool_of(&state.world, &e).expect("a tool");
    tool.tip_angle = angle;
    let cmd = ChangeTool::new(&state.world, name, tool).expect("edit");
    state.history.execute(&state.world, cmd);
    state.doc_version += 1;
}

#[test]
fn the_window_shows_the_warning_with_each_name_after_the_status_line_is_gone() {
    let mut h = shell_harness();
    let names: Vec<String> = (1..=12).map(|i| format!("Spot Drill number {i}")).collect();
    let mut table: Vec<&str> = names.iter().map(String::as_str).collect();
    table.extend(["12 mm drill", "spot drill 90 deg"]);
    import(&mut h.state_mut().state, "many", &table);
    let status = h.state().state.status.to_string();
    assert!(status.starts_with("WARNING: 12 spot drills have a guessed point angle - see Issues; imported 14 tools"), "{status}");
    *h.state_mut().state.status = "ready".to_owned();
    h.run_steps(3);
    super::issues_card::open_card(&mut h);
    let node = h
        .query_all_by_role(egui::accesskit::Role::DisclosureTriangle)
        .filter_map(|n| n.accesskit_node().label())
        .find(|l| l.starts_with("Warning: 12 spot drills have a point angle of 120 degrees that is a guess"))
        .expect("the row is drawn");
    for name in &names {
        assert!(node.contains(&format!("'{name}'")), "{name}: {node}");
    }
    assert!(node.contains("set the point angle of each tool"), "{node}");
    assert!(!node.contains("12 mm drill") && !node.contains("90 deg"), "only the guesses: {node}");
}

#[test]
fn the_warning_goes_when_the_angle_is_set_and_follows_undo_and_a_new_name() {
    let mut state = State::new();
    import(&mut state, "one", &["Spot Drill A", "Spot Drill B"]);
    assert!(warnings(&state)[0].contains("2 spot drills have") , "{:?}", warnings(&state));
    set_angle(&mut state, "Spot Drill A", 90.0);
    let left = warnings(&state);
    assert!(left.len() == 1 && left[0].contains("1 spot drill has") && left[0].contains("'Spot Drill B'") && !left[0].contains("Drill A"), "{left:?}");
    let rename = RenameTool::new(&state.world, "Spot Drill B", "Centre").expect("rename");
    state.history.execute(&state.world, rename);
    assert!(warnings(&state)[0].contains("'Centre'"), "{:?}", warnings(&state));
    set_angle(&mut state, "Centre", 142.0);
    assert!(warnings(&state).is_empty(), "each angle is set: {:?}", warnings(&state));
    // Back to before the import, and forward again: the guess is there again.
    for _ in 0..4 {
        assert!(state.history.undo(&state.world));
    }
    assert!(warnings(&state).is_empty(), "no such tool: {:?}", warnings(&state));
    assert!(state.history.redo(&state.world));
    let again = warnings(&state);
    assert!(again.len() == 1 && again[0].contains("'Spot Drill A', 'Spot Drill B'"), "{again:?}");
}

#[test]
fn a_second_import_keeps_the_first_warning_and_a_dismiss_removes_the_row() {
    let mut state = State::new();
    import(&mut state, "first", &["Spot Drill A"]);
    import(&mut state, "second", &["Spot Drill B"]);
    import(&mut state, "third", &["spot drill 90 deg"]);
    assert!(!state.status.contains("WARNING"), "a stated angle has no warning: {}", *state.status);
    let both = warnings(&state);
    assert!(both.len() == 1 && both[0].contains("'Spot Drill A', 'Spot Drill B'"), "{both:?}");
    state.dismiss_reason(crate::status_reasons::ReasonId::GuessedAngles);
    assert!(warnings(&state).is_empty());
    import(&mut state, "fourth", &["Spot Drill C"]);
    assert!(warnings(&state)[0].contains("1 spot drill has"), "{:?}", warnings(&state));
    state.clear_reasons();
    assert!(warnings(&state).is_empty(), "a new document starts without it");
}

#[test]
fn a_still_frame_builds_no_words_and_a_changed_tool_builds_them_once() {
    let mut state = State::new();
    import(&mut state, "still", &["Spot Drill A", "Spot Drill B"]);
    let builds = |state: &State| state.issues_view.reasons.guessed_angles.builds.get();
    for _ in 0..5 {
        assert_eq!(warnings(&state).len(), 1);
    }
    assert_eq!(builds(&state), 0, "a still frame builds nothing");
    set_angle(&mut state, "Spot Drill A", 90.0);
    for _ in 0..5 {
        assert_eq!(warnings(&state).len(), 1);
    }
    assert_eq!(builds(&state), 1, "the changed tool builds the words once");
}
