//! #6892 (WP13 of #6875): the content revision of `History` and the app
//! `Session` that owns world, history, path, stamp and revision. A
//! revision value never comes back, and a result made for a different
//! revision or document is refused.

use std::path::PathBuf;

use camcraft_app::commands::{Command, History, SetStock};
use camcraft_app::schema::Location;
use camcraft_app::session::{Session, StaleRevision};
use camcraft_app::setup;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// A command with no effect, so each test step is one history change.
struct Nop;

impl Command for Nop {
    fn apply(&self, _: &World) {}
    fn invert(&self, _: &World) {}
}

fn stock(world: &World) -> SetStock {
    SetStock::new(
        world,
        StockShape::Box {
            dx: 40.0,
            dy: 30.0,
            dz: 10.0,
        },
        Location::default(),
    )
    .expect("valid stock")
}

#[test]
fn history_revision_moves_on_each_change_and_never_comes_back() {
    let world = new_world();
    let mut history = History::default();
    let mut seen = vec![history.revision()];
    let mut step = |history: &History| {
        let now = history.revision();
        assert!(!seen.contains(&now), "revision {now} came back");
        seen.push(now);
    };

    history.execute(&world, Nop);
    step(&history);
    assert!(history.undo(&world));
    step(&history);
    assert!(history.redo(&world));
    step(&history);
    assert!(history.try_undo(&world).expect("no refusal"));
    step(&history);
    history.clear();
    step(&history);
}

#[test]
fn history_revision_stays_when_nothing_changed() {
    let world = new_world();
    let mut history = History::default();
    let start = history.revision();
    assert!(!history.undo(&world));
    assert!(!history.redo(&world));
    history.mark_clean();
    history.begin_group("empty");
    assert!(!history.commit_group(), "an empty group folds nothing");
    history.begin_group("cancelled");
    assert!(history.cancel_group());
    assert!(!history.rollback_group(&world), "no group is open");
    assert_eq!(history.revision(), start);
}

#[test]
fn history_revision_moves_on_group_commit_and_rollback() {
    let world = new_world();
    let mut history = History::default();

    history.begin_group("turn");
    history.execute(&world, Nop);
    let inside = history.revision();
    assert!(history.commit_group());
    assert_ne!(history.revision(), inside, "a fold changes the undo stack");

    history.begin_group("refused turn");
    history.execute(&world, Nop);
    let before_rollback = history.revision();
    assert!(history.rollback_group(&world));
    assert_ne!(history.revision(), before_rollback);
}

#[test]
fn two_histories_never_share_a_revision() {
    let a = History::default();
    let b = History::default();
    assert_ne!(a.revision(), b.revision());
}

#[test]
fn session_refuses_a_result_of_an_older_revision() {
    let mut session = Session::new();
    let seen = session.revision();
    assert_eq!(session.check(seen), Ok(()));

    let cmd = stock(session.world());
    session.execute(cmd);
    let now = session.revision();
    assert_eq!(session.check(seen), Err(StaleRevision { seen, now }));
    assert!(setup::stock_entity(session.world(), None).is_some());

    assert!(session.undo());
    assert!(setup::stock_entity(session.world(), None).is_none());
    let after_undo = session
        .check(seen)
        .expect_err("undo is a new revision, not the old one");
    assert!(after_undo.to_string().contains("stale"), "{after_undo}");
    assert!(session.redo());
    assert!(session.check(now).is_err(), "redo is a new revision too");
}

#[test]
fn session_refuses_a_revision_of_a_different_document() {
    let a = Session::new();
    let b = Session::new();
    assert!(b.check(a.revision()).is_err());
}

#[test]
fn session_replace_starts_a_clean_document_with_a_new_revision() {
    let mut session = Session::new();
    let cmd = stock(session.world());
    session.execute(cmd);
    assert!(session.history().is_dirty());
    let before = session.revision();

    let path = PathBuf::from("loaded.camproj");
    session.replace(new_world(), Some(path.clone()), None);
    assert_ne!(session.revision(), before);
    assert!(session.history().is_empty());
    assert!(!session.history().is_dirty());
    assert_eq!(session.path(), Some(path.as_path()));
    assert!(setup::stock_entity(session.world(), None).is_none());

    let loaded = session.revision();
    session.set_path(None);
    session.set_stamp(None);
    session.history_mut().mark_clean();
    assert_eq!(
        session.revision(),
        loaded,
        "path, stamp and save state are not content"
    );

    session.reset();
    assert_ne!(session.revision(), loaded);
    assert_eq!(session.path(), None);
}

#[test]
fn session_parts_change_moves_the_revision() {
    let mut session = Session::new();
    let before = session.revision();
    let (world, history) = session.parts();
    history.execute(world, Nop);
    assert_ne!(session.revision(), before);
}
