//! Labelled command batching (#1942): `BatchCommand`, `History::begin_group`,
//! `History::commit_group`, `History::cancel_group`, `History::rollback_group`
//! (#6879), clean/dirty tracking, empty groups, nested groups, and
//! reverse-order undo.
//!
//! Gate map (M4.4): covers app::commands (batch, mod, history_read, history_undo), app::session.

#[path = "batch_undo/session_revision.rs"] mod session_revision; // #6892

use camcraft_app::commands::{
    AddTool, BatchCommand, CreateOperation, History, SetStock,
};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn face_params() -> OpParams {
    camcraft_app::operation::seed_params(0)
}

#[test]
fn begin_and_commit_group_folds_multi_command_turn_into_one_undo_step() {
    let world = new_world();
    let mut history = History::default();
    assert!(!history.is_dirty());

    history.begin_group("AI chat: setup and face");
    assert!(history.in_group());

    let stock_cmd = SetStock::new(
        &world,
        StockShape::Box {
            dx: 80.0,
            dy: 80.0,
            dz: 20.0,
        },
        Location::default(),
    )
    .expect("valid stock");
    history.execute(&world, stock_cmd);

    let (_, tool) = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .expect("catalog tool");
    let tool_cmd = AddTool::new(&world, "EM-0400-2FL", tool).expect("valid tool");
    history.execute(&world, tool_cmd);

    let op_cmd = CreateOperation::new(
        &world,
        "Face1",
        "EM-0400-2FL",
        SrcRef::Stock,
        face_params(),
    )
    .expect("valid operation");
    history.execute(&world, op_cmd);

    assert!(history.commit_group());
    assert!(!history.in_group());
    assert_eq!(history.done_len(), 1);
    assert_eq!(history.top_label(), Some("AI chat: setup and face"));
    assert!(history.is_dirty());
    assert!(model::find_by_name(&world, "Face1").is_some());
    assert!(model::find_by_name(&world, "EM-0400-2FL").is_some());
    assert!(setup::stock_entity(&world, None).is_some());

    // One undo reverts all three commands in reverse order (op -> tool -> stock).
    assert!(history.undo(&world));
    assert_eq!(history.done_len(), 0);
    assert!(!history.is_dirty());
    assert!(model::find_by_name(&world, "Face1").is_none());
    assert!(model::find_by_name(&world, "EM-0400-2FL").is_none());
    assert!(setup::stock_entity(&world, None).and_then(|e| model::stock_def_of(&world, &e)).is_none());

    // One redo brings all three back in forward order.
    assert!(history.redo(&world));
    assert_eq!(history.done_len(), 1);
    assert!(history.is_dirty());
    assert!(model::find_by_name(&world, "Face1").is_some());
    assert!(model::find_by_name(&world, "EM-0400-2FL").is_some());
    assert!(setup::stock_entity(&world, None).and_then(|e| model::stock_def_of(&world, &e)).is_some());
}

#[test]
fn empty_and_nested_groups_and_direct_batch_command_behave_cleanly() {
    let world = new_world();
    let mut history = History::default();

    // Empty group leaves no undo entry.
    history.begin_group("empty");
    assert!(!history.commit_group());
    assert!(!history.in_group());
    assert_eq!(history.done_len(), 0);
    assert!(!history.is_dirty());

    // Direct BatchCommand construction and nested group commit.
    let (_, tool) = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .expect("catalog tool");
    let batch = BatchCommand::new(
        "direct",
        vec![Box::new(AddTool::new(&world, "EM-0400-2FL", tool.clone()).expect("tool"))],
    );
    assert_eq!(batch.label(), "direct");
    assert_eq!(batch.len(), 1);
    assert!(!batch.is_empty());

    history.begin_group("outer");
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 50.0,
                dy: 50.0,
                dz: 10.0,
            },
            Location::default(),
        )
        .expect("stock"),
    );
    history.begin_group("inner");
    history.execute(&world, batch);
    assert!(history.commit_group());
    assert!(history.in_group());
    assert!(history.commit_group());
    assert!(!history.in_group());
    assert_eq!(history.done_len(), 1);
    assert_eq!(history.top_label(), Some("outer"));

    history.mark_clean();
    assert!(!history.is_dirty());
    assert!(history.undo(&world));
    assert!(history.is_dirty());
    assert!(model::find_by_name(&world, "EM-0400-2FL").is_none());
    assert!(history.redo(&world));
    assert!(!history.is_dirty());
    assert!(model::find_by_name(&world, "EM-0400-2FL").is_some());
}

#[test]
fn cancel_group_keeps_existing_commands_separate() {
    let world = new_world();
    let mut history = History::default();
    history.begin_group("interrupted");
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 40.0,
                dy: 40.0,
                dz: 10.0,
            },
            Location::default(),
        )
        .expect("stock"),
    );
    let (_, tool) = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .expect("catalog tool");
    history.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    assert!(history.cancel_group());
    assert!(!history.in_group());
    assert_eq!(history.done_len(), 2);
}

/// #6879: a refusal rolls the group back. The group's commands leave no
/// trace on the world, the redo stack the group took aside is restored, and
/// its entry still re-applies.
#[test]
fn rollback_group_undoes_its_commands_and_restores_the_redo_stack() {
    let world = new_world();
    let mut history = History::default();

    // One committed command, then an undo: the redo stack holds its entry.
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 40.0,
                dy: 40.0,
                dz: 10.0,
            },
            Location::default(),
        )
        .expect("stock"),
    );
    assert!(history.undo(&world));
    assert!(history.can_redo());
    assert_eq!(history.done_len(), 0);

    // A group that a refusal undoes: its commands leave no trace.
    history.begin_group("post with change");
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 80.0,
                dy: 80.0,
                dz: 20.0,
            },
            Location::default(),
        )
        .expect("stock 2"),
    );
    let (_, tool) = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .expect("catalog tool");
    history.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    assert!(history.in_group());

    assert!(history.rollback_group(&world));
    assert!(!history.in_group());
    assert_eq!(history.done_len(), 0);
    assert!(history.can_redo());
    assert!(model::find_by_name(&world, "EM-0400-2FL").is_none());
    assert!(setup::stock_entity(&world, None).is_none());

    // The redo entry still re-applies what the undo took back.
    assert!(history.redo(&world));
    assert_eq!(history.done_len(), 1);
    assert!(setup::stock_entity(&world, None).is_some());
    assert!(!history.can_redo());
}

/// A box stock command of edge `d` for the #6879 history traces.
fn stock(world: &flecs_ecs::prelude::World, d: f64) -> SetStock {
    let shape = StockShape::Box { dx: d, dy: d, dz: d / 4.0 };
    SetStock::new(world, shape, Location::default()).expect("stock")
}

/// #6879: a group that ran no command leaves the redo stack as it was, for
/// an empty commit and for a cancel.
#[test]
fn empty_group_commit_and_cancel_keep_the_redo_stack() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, stock(&world, 40.0));
    assert!(history.undo(&world));
    assert!(history.can_redo());

    history.begin_group("empty");
    assert!(!history.commit_group());
    assert!(history.can_redo(), "an empty commit keeps the redo stack");

    history.begin_group("cancelled");
    assert!(history.cancel_group());
    assert!(history.can_redo(), "a cancel with no command keeps the redo stack");
}

/// #6879: a committed group with a command is a successful write, so the
/// redo stack stays clear, as any executed command clears it.
#[test]
fn commit_group_with_a_command_clears_the_redo_stack() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, stock(&world, 40.0));
    assert!(history.undo(&world));
    history.begin_group("group");
    history.execute(&world, stock(&world, 80.0));
    assert!(history.commit_group());
    assert!(!history.can_redo());
    assert_eq!(history.done_len(), 1);
}

/// #6879 review: an AI turn opens a group, and the MCP `redo` in that turn
/// still finds the redo entries that were there before the turn.
#[test]
fn an_open_ai_turn_group_keeps_the_existing_redo_available() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, stock(&world, 40.0));
    assert!(history.undo(&world));

    history.begin_group("AI chat turn");
    assert!(history.can_redo(), "opening a group must not hide the redo stack");
    assert!(history.redo(&world));
    assert!(setup::stock_entity(&world, None).is_some());
    assert!(history.commit_group());
    assert_eq!(history.done_len(), 1);
    assert!(history.undo(&world));
    assert!(setup::stock_entity(&world, None).is_none());
}

/// #6879 review: an MCP `undo` inside an AI turn stays redoable after the
/// turn ends through `cancel_group`.
#[test]
fn an_ai_turn_undo_stays_redoable_after_the_turn_is_cancelled() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, stock(&world, 40.0));

    history.begin_group("AI chat turn");
    assert!(history.undo(&world));
    assert!(history.cancel_group());
    assert!(history.can_redo(), "the AI undo must stay redoable");
    assert!(history.redo(&world));
    assert!(setup::stock_entity(&world, None).is_some());
    assert_eq!(history.done_len(), 1);
}

/// #6879: a rollback of a group that only redid steps undoes them as steps,
/// so they stay on the redo stack.
#[test]
fn rollback_of_a_redo_only_group_keeps_the_steps_redoable() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, stock(&world, 40.0));
    assert!(history.undo(&world));

    history.begin_group("redo only");
    assert!(history.redo(&world));
    assert!(history.rollback_group(&world));
    assert_eq!(history.done_len(), 0);
    assert!(setup::stock_entity(&world, None).is_none());
    assert!(history.redo(&world));
    assert!(setup::stock_entity(&world, None).is_some());
}

/// #6879: an inner group that committed hands the state before it to the
/// outer group, so a rollback of the outer group restores the redo stack
/// and the clean state.
#[test]
fn rollback_of_an_outer_group_restores_what_a_committed_inner_group_cleared() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, stock(&world, 40.0));
    history.mark_clean();
    assert!(history.undo(&world));
    assert!(history.is_dirty());

    history.begin_group("outer");
    history.begin_group("inner");
    history.execute(&world, stock(&world, 80.0));
    assert!(history.commit_group());
    assert!(!history.can_redo());
    assert!(history.rollback_group(&world));

    assert!(!history.in_group());
    assert_eq!(history.done_len(), 0);
    assert!(setup::stock_entity(&world, None).is_none());
    assert!(history.redo(&world));
    assert!(!history.is_dirty(), "redo reaches the saved point again");
}
