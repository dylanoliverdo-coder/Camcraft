//! #6827: whole-program regeneration, using the project's own operation and history fixtures.

use super::*;
use camcraft_app::commands::{CreateSetup, FinishedProgramRound, ProgramBatch, RecordGenerationFailure, RegenerateProgram};

fn add_face(world: &World, history: &mut History, name: &str, tool: &str) {
    let op = CreateOperation::new(world, name, tool, SrcRef::Stock, face_params());
    history.execute(world, op.expect("create face"));
}

#[test]
fn a_clean_path_and_its_ungenerated_follower_rebuild_in_one_undo_step() {
    let (world, mut history) = face_world();
    let first = model::find_by_name(&world, "Face1").expect("face");
    let good = cache(&world, "Face1").expect("generated path");
    // Simulate an outdated result that the input stamp cannot detect.
    // Its signature also changes the inputs read by the next operation.
    let mut short = good.path.clone();
    short.moves.truncate(1);
    let old = Toolpath::new(short, good.warnings.clone());
    assert_ne!(old.path_sig(), good.path_sig());
    first.entity_view(&world).set(old.clone());
    add_face(&world, &mut history, "Face2", "EM-0400-2FL");
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    assert_eq!(status(&world, "Face2"), OpStatus::Never);
    assert!(RegenerateAll::new(&world).is_empty(), "neither is stale");

    let before = history.done_len();
    let cmd = RegenerateProgram::new(&world);
    assert!(cmd.refusals().is_empty(), "{:?}", cmd.refusals());
    assert_eq!(cmd.regenerated(), 2);
    assert!(!cmd.is_empty());
    assert_eq!(cache(&world, "Face1").as_ref(), Some(&old));
    assert_eq!(cache(&world, "Face2"), None);

    history.execute(&world, cmd);
    assert_eq!(history.done_len(), before + 1);
    assert_eq!(cache(&world, "Face1").as_ref(), Some(&good));
    assert_eq!(status(&world, "Face2"), OpStatus::Ok, "reads the rebuilt first path");
    let second = cache(&world, "Face2").expect("new path");
    assert!(history.undo(&world));
    assert_eq!(cache(&world, "Face1"), Some(old));
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    assert_eq!(cache(&world, "Face2"), None);
    assert_eq!(status(&world, "Face2"), OpStatus::Never);
    assert!(history.redo(&world));
    assert_eq!(cache(&world, "Face1"), Some(good));
    assert_eq!(cache(&world, "Face2"), Some(second));
    assert_eq!(status(&world, "Face2"), OpStatus::Ok);
}

#[test]
fn every_refusal_is_named_and_a_later_operation_still_runs() {
    let (world, mut history) = face_world();
    add_face(&world, &mut history, "Face2", "EM-0400-2FL");
    add_tool(&world, &mut history, "EM-0600-4FL");
    add_face(&world, &mut history, "Face3", "EM-0600-4FL");
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete tool"));
    let old = cache(&world, "Face1");
    let cmd = RegenerateProgram::new(&world);
    assert_eq!(cmd.refusals().len(), 2, "{:?}", cmd.refusals());
    for name in ["Face1", "Face2"] {
        assert!(cmd.refusals().iter().any(|(op, why)| op == name && why.contains("EM-0400-2FL")),
            "{name}: {:?}", cmd.refusals());
    }
    assert_eq!(cmd.regenerated(), 1);
    history.execute(&world, cmd);
    assert_eq!(cache(&world, "Face1"), old);
    assert_ne!(status(&world, "Face1"), OpStatus::Ok);
    assert_eq!(cache(&world, "Face2"), None);
    assert_eq!(status(&world, "Face3"), OpStatus::Ok);
    assert!(history.undo(&world));
    assert_eq!(cache(&world, "Face3"), None);
}

#[test]
fn a_refused_clean_operation_loses_its_success_stamp_until_undo() {
    let (world, mut history) = face_world();
    let first = model::find_by_name(&world, "Face1").expect("face");
    let old = cache(&world, "Face1");
    // As in tool_after_state: an old job can carry a matching stamp
    // even though the operation now fails the tool-family check.
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete mill"));
    let blade = AddTool::new(&world, "EM-0400-2FL", catalog_tool("GT-0200"));
    history.execute(&world, blade.expect("replace tool"));
    let mut op = model::operation_of(&world, &first).expect("face");
    op.stamp = operation::op_stamp(&world, &op, "Face1");
    first.entity_view(&world).set(op.clone());
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);

    let cmd = RegenerateProgram::new(&world);
    assert_eq!(cmd.regenerated(), 0);
    assert!(matches!(cmd.refusals(), [(name, why)] if name == "Face1" && why.contains("grooving blade")));
    assert!(!cmd.is_empty(), "the failure record is undoable");
    assert_eq!(status(&world, "Face1"), OpStatus::Ok, "nothing written before apply");
    history.execute(&world, cmd);
    assert_eq!(cache(&world, "Face1"), old);
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
    assert_eq!(model::operation_of(&world, &first).expect("face").stamp, None);
    assert!(history.undo(&world));
    assert_eq!(model::operation_of(&world, &first), Some(op));
    assert_eq!(operation::failure_of(&world, &first), None);
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
}

#[test]
fn undo_of_a_successful_retry_restores_the_failure_record() {
    let (world, mut history) = face_world();
    let first = model::find_by_name(&world, "Face1").expect("face");
    let err = CommandError::Machining("Face1: earlier failure".into());
    history.execute(&world, RecordGenerationFailure::new(&world, "Face1", &err).expect("record"));
    let record = operation::failure_of(&world, &first).expect("failure");
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
    let cmd = RegenerateProgram::new(&world);
    assert_eq!(operation::failure_of(&world, &first).as_ref(), Some(&record));
    history.execute(&world, cmd);
    assert_eq!(operation::failure_of(&world, &first), None);
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    assert!(history.undo(&world));
    assert_eq!(operation::failure_of(&world, &first), Some(record));
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
}

#[test]
fn a_stock_edit_invalidates_a_finished_program_round() {
    let (world, mut history) = face_world();
    let old = cache(&world, "Face1");
    let mut batch = ProgramBatch::new(&world);
    let result = batch.next_round(&world).expect("clean face stages").finish();
    assert!(batch.still_current(&world, &result));
    // The operation itself is unchanged. Check the inputs it read too.
    box_stock(&world, &mut history, 64.0, 60.0, 20.0);
    assert!(!batch.still_current(&world, &result));
    assert_eq!(cache(&world, "Face1"), old);
    assert_eq!(status(&world, "Face1"), OpStatus::Stale);
}

#[test]
fn cancelling_after_a_round_leaves_no_intermediate_writes() {
    let (world, mut history) = face_world();
    let err = CommandError::Machining("Face1: earlier failure".into());
    history.execute(&world, RecordGenerationFailure::new(&world, "Face1", &err).expect("record"));
    add_face(&world, &mut history, "Face2", "EM-0400-2FL");
    let before = history.top_id();
    let old = cache(&world, "Face1");
    let mut batch = ProgramBatch::new(&world);
    let first = batch.next_round(&world).expect("first round");
    assert_eq!(first.names().collect::<Vec<_>>(), ["Face1"]);
    batch.land(&world, first.finish());
    let second = batch.next_round(&world).expect("dependent round");
    assert_eq!(second.names().collect::<Vec<_>>(), ["Face2"]);
    let result = second.finish();
    assert!(batch.still_current(&world, &result));
    drop(batch);
    assert_eq!(history.top_id(), before);
    assert_eq!(cache(&world, "Face1"), old);
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
    assert_eq!(cache(&world, "Face2"), None);
    assert_eq!(status(&world, "Face2"), OpStatus::Never);
}

#[test]
fn an_empty_program_has_no_work_or_refusals() {
    let cmd = RegenerateProgram::new(&new_world());
    assert!(cmd.is_empty());
    assert_eq!(cmd.regenerated(), 0);
    assert!(cmd.refusals().is_empty());
}

/// Everything `still_current` must leave alone, for every operation.
fn program_state(world: &World, names: &[&str]) -> Vec<(Option<Operation>, Option<operation::GenFailure>, Option<Toolpath>)> {
    names
        .iter()
        .map(|name| {
            let e = model::find_by_name(world, name);
            (
                e.as_ref().and_then(|e| model::operation_of(world, e)),
                e.as_ref().and_then(|e| operation::failure_of(world, e)),
                e.as_ref().and_then(|e| model::toolpath_of(world, e)),
            )
        })
        .collect()
}

fn swap_for_blade(world: &World, history: &mut History) {
    history.execute(world, DeleteEntity::new(world, "EM-0400-2FL").expect("delete mill"));
    let blade = AddTool::new(world, "EM-0400-2FL", catalog_tool("GT-0200"));
    history.execute(world, blade.expect("replace tool"));
}

fn restore_mill(world: &World, history: &mut History) {
    history.execute(world, DeleteEntity::new(world, "EM-0400-2FL").expect("delete blade"));
    add_tool(world, history, "EM-0400-2FL");
}

/// Face1 lands; Face2 is refused for a missing tool, so its own reads cannot
/// change when Face1 does: only the check of the landed round can notice.
fn landed_then_refused(blade: bool) -> (World, History, ProgramBatch, FinishedProgramRound) {
    let (world, mut history) = face_world();
    add_tool(&world, &mut history, "EM-0600-4FL");
    add_face(&world, &mut history, "Face2", "EM-0600-4FL");
    history.execute(&world, DeleteEntity::new(&world, "EM-0600-4FL").expect("delete tool"));
    if blade {
        swap_for_blade(&world, &mut history);
    }
    let mut batch = ProgramBatch::new(&world);
    let first = batch.next_round(&world).expect("Face1 round");
    batch.land(&world, first.finish());
    let second = batch.next_round(&world).expect("Face2 round").finish();
    (world, history, batch, second)
}

#[test]
fn a_failure_that_landed_earlier_is_checked_and_never_written_into_the_world() {
    let (world, mut history, batch, second) = landed_then_refused(true);
    assert!(batch.still_current(&world, &second), "nothing changed yet");

    // The user fixes Face1 while the second round runs.
    restore_mill(&world, &mut history);
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("regenerate Face1"));
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    let fixed = program_state(&world, &["Face1", "Face2"]);

    assert!(!batch.still_current(&world, &second), "the landed failure is old");
    assert_eq!(program_state(&world, &["Face1", "Face2"]), fixed, "the check writes nothing");
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
}

#[test]
fn a_deleted_operation_with_incomplete_inputs_is_never_current() {
    let (world, mut history) = face_world();
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete tool"));
    let mut batch = ProgramBatch::new(&world);
    let round = batch.next_round(&world).expect("round").finish();
    assert!(batch.still_current(&world, &round), "same world");

    history.execute(&world, DeleteEntity::new(&world, "Face1").expect("delete op"));
    assert!(!batch.still_current(&world, &round), "Face1 is gone");
    assert!(history.undo(&world));
    assert!(
        !batch.still_current(&world, &round),
        "#6997: undo restores a new entity, so the refusal is for the old target"
    );
}

#[test]
fn a_refusal_for_a_deleted_then_restored_operation_writes_no_failure_record() {
    let (world, mut history) = face_world();
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete tool"));
    let mut batch = ProgramBatch::new(&world);
    let round = batch.next_round(&world).expect("round").finish();
    history.execute(&world, DeleteEntity::new(&world, "Face1").expect("delete op"));
    assert!(history.undo(&world));
    // The caller lands a round only while it is current; this one is not,
    // so the old refusal is never recorded on the restored operation.
    assert!(!batch.still_current(&world, &round));
    let restored = model::find_by_name(&world, "Face1").expect("restored Face1");
    assert!(operation::failure_of(&world, &restored).is_none(), "no failure record");
}

fn face_params_with_feed(feed_to: f64) -> OpParams {
    let mut params = face_params();
    if let OpParams::Face { feed, .. } = &mut params {
        *feed = feed_to;
    }
    params
}

#[test]
fn an_edit_of_an_operation_with_incomplete_inputs_makes_its_refusal_stale() {
    let (world, mut history) = face_world();
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete tool"));
    let mut batch = ProgramBatch::new(&world);
    let round = batch.next_round(&world).expect("round").finish();
    assert!(batch.still_current(&world, &round));
    let edit = EditOperationParams::new(&world, "Face1", face_params_with_feed(900.0));
    history.execute(&world, edit.expect("edit"));
    assert!(!batch.still_current(&world, &round), "the inputs read None before and after the edit");
}

#[test]
fn a_recreated_operation_of_the_same_name_is_not_the_one_that_was_staged() {
    let (world, mut history) = face_world();
    let mut batch = ProgramBatch::new(&world);
    let round = batch.next_round(&world).expect("round").finish();
    assert!(batch.still_current(&world, &round));
    history.execute(&world, DeleteEntity::new(&world, "Face1").expect("delete op"));
    let op = CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params_with_feed(900.0));
    history.execute(&world, op.expect("recreate"));
    assert!(!batch.still_current(&world, &round), "other parameters, same name");
}

#[test]
fn a_deleted_landed_operation_makes_the_batch_stale() {
    let (world, mut history, batch, second) = landed_then_refused(false);
    assert!(batch.still_current(&world, &second));
    history.execute(&world, DeleteEntity::new(&world, "Face1").expect("delete landed op"));
    assert!(!batch.still_current(&world, &second), "a landed operation is gone");
}

#[test]
fn a_deleted_staged_path_operation_makes_the_batch_stale() {
    let (world, mut history) = face_world();
    add_face(&world, &mut history, "Face2", "EM-0400-2FL");
    let mut batch = ProgramBatch::new(&world);
    let first = batch.next_round(&world).expect("Face1");
    batch.land(&world, first.finish());
    let second = batch.next_round(&world).expect("Face2").finish();
    assert!(batch.still_current(&world, &second));
    history.execute(&world, DeleteEntity::new(&world, "Face2").expect("delete round op"));
    assert!(!batch.still_current(&world, &second), "the round's operation is gone");
    assert!(history.undo(&world));
    assert!(model::find_by_name(&world, "Face2").is_some(), "undo restored Face2");
    // #4444 S2: the restored operation has a new entity, so it is a new target.
    assert!(!batch.still_current(&world, &second), "the old round must not land on it");
}

#[test]
fn a_landed_round_is_stale_when_only_its_own_inputs_changed() {
    let (world, mut history, batch, second) = landed_then_refused(false);
    assert!(batch.still_current(&world, &second));
    // Only Face1 reads this tool; its operation and cache are unchanged.
    let mut tool = catalog_tool("EM-0400-2FL");
    tool.diameter = 5.0;
    tool.shank_d = 5.0;
    history.execute(&world, ChangeTool::new(&world, "EM-0400-2FL", tool).expect("changed tool"));
    assert!(!batch.still_current(&world, &second), "Face1 would be written with the old tool");
}

#[test]
fn a_stale_check_leaves_the_world_as_it_found_it_after_a_cancel() {
    let (world, mut history) = face_world();
    add_tool(&world, &mut history, "EM-0600-4FL");
    add_face(&world, &mut history, "Face2", "EM-0600-4FL");
    add_face(&world, &mut history, "Face3", "EM-0600-4FL");
    let mut batch = ProgramBatch::new(&world);
    for _ in 0..2 {
        let round = batch.next_round(&world).expect("round");
        batch.land(&world, round.finish());
    }
    let third = batch.next_round(&world).expect("Face3").finish();
    // Face3 changes: the check applied Face1 and Face2 before it saw that.
    let edit = EditOperationParams::new(&world, "Face3", face_params_with_feed(800.0));
    history.execute(&world, edit.expect("edit"));
    let names = ["Face1", "Face2", "Face3"];
    let before = program_state(&world, &names);
    assert!(!batch.still_current(&world, &third));
    assert_eq!(program_state(&world, &names), before, "applied part was undone");
    drop(batch);
    assert_eq!(program_state(&world, &names), before, "cancel writes nothing");
}

#[test]
fn a_landed_refusal_without_a_record_reads_current_until_its_operation_changes() {
    let (world, mut history) = face_world();
    add_tool(&world, &mut history, "EM-0600-4FL");
    add_face(&world, &mut history, "Face2", "EM-0600-4FL");
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete tool"));
    history.execute(&world, DeleteEntity::new(&world, "EM-0600-4FL").expect("delete tool"));
    let mut batch = ProgramBatch::new(&world);
    let first = batch.next_round(&world).expect("Face1 round");
    batch.land(&world, first.finish());
    let second = batch.next_round(&world).expect("Face2 round").finish();
    let names = ["Face1", "Face2"];
    let before = program_state(&world, &names);
    assert!(batch.still_current(&world, &second), "a refusal with no record writes nothing and stays current");
    assert_eq!(program_state(&world, &names), before);

    let edit = EditOperationParams::new(&world, "Face1", face_params_with_feed(900.0));
    history.execute(&world, edit.expect("edit"));
    assert!(!batch.still_current(&world, &second), "its operation changed since the refusal");
}

#[test]
fn a_landed_failure_record_reads_current_twice_and_is_never_left_applied() {
    let (world, mut history, batch, second) = landed_then_refused(true);
    let names = ["Face1", "Face2"];
    let before = program_state(&world, &names);
    for _ in 0..2 {
        assert!(batch.still_current(&world, &second));
        assert_eq!(program_state(&world, &names), before, "the record is applied for the check only");
    }
    assert_ne!(status(&world, "Face1"), OpStatus::Failed, "the record is not left in the world");
    let cmd = batch.finish();
    history.execute(&world, cmd);
    assert_eq!(status(&world, "Face1"), OpStatus::Failed, "landed once");
    assert!(history.undo(&world));
    assert_eq!(program_state(&world, &names), before);
}

#[test]
fn only_multi_job_regenerate_rounds_run_as_batch_tasks() {
    // The diagnostic counter is process-wide. Only this test runs in the child.
    const CHILD: &str = "CAMCRAFT_TEST_REGENERATE_BATCH_TASKS";
    if std::env::var_os(CHILD).is_none() {
        assert!(std::process::Command::new(std::env::current_exe().expect("own test binary"))
            .args(["--exact", "regenerate_program::only_multi_job_regenerate_rounds_run_as_batch_tasks"])
            .env(CHILD, "1").status().expect("run isolated test").success());
        return;
    }
    let (world, mut history) = face_world();
    box_stock(&world, &mut history, 64.0, 60.0, 20.0);
    for (jobs, tasks) in [(1, 0), (2, 2)] {
        if jobs == 2 {
            history.execute(&world, CreateSetup::new(&world, Some("First"), None).expect("first setup"));
            history.execute(&world, CreateSetup::new(&world, Some("Second"), Some("First")).expect("second setup"));
            add_face(&world, &mut history, "Face2", "EM-0400-2FL");
            history.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate face"));
            box_stock(&world, &mut history, 68.0, 60.0, 20.0);
        }
        for watched in [false, true] {
            let round = RegenerateBatch::new(&world).next_round(&world).expect("the stale faces stage");
            let (staged, before) = (round.names().count(), camcraft_motion::parallel::batch_tasks_run());
            let _done = if watched { round.finish_watched(std::sync::Arc::default(), Vec::new()) } else { round.finish() };
            assert_eq!((staged, camcraft_motion::parallel::batch_tasks_run() - before), (jobs, tasks), "watched {watched}: staged jobs and batch tasks");
        }
    }
}
