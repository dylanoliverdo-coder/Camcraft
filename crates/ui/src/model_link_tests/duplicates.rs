//! #5127: Browser and link-watcher imports update every linked copy.
//! Provenance: CamCraft's own UI fixtures.

use super::{Dir, INTERVAL, linked_job, tick};
use crate::state::CommandKind;
use camcraft_app::commands::{MoveModel, SetModelSource, TagFixture};
use camcraft_app::geometry::{Point3, quat_from_yaw};
use camcraft_app::model;
use camcraft_app::schema::Location;

fn revision(state: &crate::state::State, name: &str) -> u64 {
    model::find_by_name(&state.world, name).map_or(0, |entity| model::rev_of(&state.world, &entity))
}

fn pose(state: &crate::state::State, name: &str) -> Location {
    model::find_by_name(&state.world, name)
        .and_then(|entity| model::transform_of(&state.world, &entity))
        .expect(name)
}

#[test]
fn watcher_updates_every_linked_copy_once_and_undo_stays_undone() {
    let dir = Dir::new("duplicate-watcher");
    let mut state = linked_job(&dir.part());
    state.run(CommandKind::DuplicateModel("part".to_string()));
    state.history.execute(
        &state.world,
        MoveModel::new(
            &state.world,
            "part (2)",
            Location {
                pos: Point3::new(12.0, 13.0, 14.0),
                rot: quat_from_yaw(0.35),
            },
        )
        .expect("move copy"),
    );
    let poses = [pose(&state, "part"), pose(&state, "part (2)")];
    let mut at = std::time::Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 8.0);
    tick(&mut state, &mut at, 2);
    assert_eq!(revision(&state, "part"), 2, "{}", state.status);
    assert_eq!(revision(&state, "part (2)"), 2, "{}", state.status);
    assert_eq!([pose(&state, "part"), pose(&state, "part (2)")], poses);

    assert!(state.history.undo(&state.world));
    assert_eq!(revision(&state, "part"), 1);
    assert_eq!(revision(&state, "part (2)"), 1);
    tick(&mut state, &mut at, 2);
    tick(&mut state, &mut at, 2);
    assert_eq!(
        revision(&state, "part"),
        1,
        "the watched batch stays undone"
    );
    assert_eq!(
        revision(&state, "part (2)"),
        1,
        "the acted digest covers every target"
    );
}

#[test]
fn manual_import_updates_every_linked_model_but_not_an_unlinked_copy() {
    let dir = Dir::new("duplicate-manual");
    let mut state = linked_job(&dir.part());
    state.run(CommandKind::DuplicateModel("part".to_string()));
    state.run(CommandKind::DuplicateModel("part".to_string()));
    state.history.execute(
        &state.world,
        SetModelSource::unlink(&state.world, "part (3)").expect("unlink third copy"),
    );
    dir.write(10.0, 10.0, 9.0);
    state.run(CommandKind::ImportFile(dir.part()));
    state.settle();
    assert_eq!(revision(&state, "part"), 2, "{}", state.status);
    assert_eq!(revision(&state, "part (2)"), 2, "{}", state.status);
    assert_eq!(
        revision(&state, "part (3)"),
        1,
        "unlinked copy stands still"
    );
    assert!(state.history.undo(&state.world));
    assert_eq!(revision(&state, "part"), 1);
    assert_eq!(revision(&state, "part (2)"), 1);
    assert_eq!(revision(&state, "part (3)"), 1);
}

#[test]
fn a_fixture_reimport_selects_the_only_linked_fixture_before_history() {
    let dir = Dir::new("duplicate-fixture-target");
    let mut state = linked_job(&dir.part());
    state.run(CommandKind::DuplicateModel("part".to_string()));
    state.history.execute(
        &state.world,
        TagFixture::new(&state.world, "part (2)", None).expect("tag fixture copy"),
    );
    dir.write(10.0, 10.0, 9.0);
    state.import_as_fixture = Some(None);
    state.run(CommandKind::ImportFile(dir.part()));
    state.settle();

    assert_eq!(revision(&state, "part"), 1, "{}", state.status);
    assert_eq!(revision(&state, "part (2)"), 2, "{}", state.status);
    let fixture = model::find_by_name(&state.world, "part (2)").expect("fixture copy");
    assert!(model::is_fixture(&state.world, &fixture));
    assert!(state.status.contains("updated part (2)"), "{}", state.status);
}

#[test]
fn a_fixture_reimport_refuses_ambiguous_linked_fixtures_without_writes() {
    let dir = Dir::new("duplicate-fixture-ambiguous");
    let mut state = linked_job(&dir.part());
    for expected in ["part (2)", "part (3)"] {
        state.run(CommandKind::DuplicateModel("part".to_string()));
        state.history.execute(
            &state.world,
            TagFixture::new(&state.world, expected, None).expect("tag fixture copy"),
        );
    }
    let history_before = state.history.done_len();
    dir.write(10.0, 10.0, 9.0);
    state.import_as_fixture = Some(None);
    state.run(CommandKind::ImportFile(dir.part()));
    state.settle();

    assert_eq!(state.history.done_len(), history_before);
    assert_eq!(revision(&state, "part"), 1);
    assert_eq!(revision(&state, "part (2)"), 1);
    assert_eq!(revision(&state, "part (3)"), 1);
    assert!(
        state.status.contains("several models") && state.status.contains("unambiguous fixture"),
        "{}",
        state.status
    );
}
