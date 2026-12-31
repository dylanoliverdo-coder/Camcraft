//! Gate map: covers ui::egui_app::op_page and ui::gen_worker.
//! Provenance: original tests over the Contour Properties page.

use super::*;
use crate::state::ErrorScope;

fn start(h: &mut H) -> std::sync::mpsc::Sender<camcraft_app::jobs::Outcome> {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(2);
    tx
}

fn refuse(h: &mut H) {
    start(h).send(Err(camcraft_app::commands::CommandError::Machining("refused".into()))).expect("the worker is listening");
    h.run_steps(3);
}

fn shows(h: &H, label: &str) -> bool {
    h.get_by_role_and_label(Role::Pane, "Properties").query_by_label(label).is_some()
}

fn apply(h: &mut H, command: CommandKind) {
    h.state_mut().state.pending.push_back(command);
    h.run_steps(3);
}

#[test]
fn cancelling_a_retry_restores_the_plain_cached_status() {
    let mut h = contour();
    super::super::operation_state::generate_shallow(&mut h);
    for (running, idle) in [("was up to date", "Up to date"), ("last run failed", "Failed")] {
        if idle == "Failed" {
            refuse(&mut h);
        }
        let history = h.state().state.history.done_len();
        let tx = start(&mut h);
        assert!(shows(&h, running));
        h.get_by_label(crate::egui_app::view_notices::CANCEL).click();
        h.run_steps(3);
        assert!(shows(&h, idle));
        assert!(!shows(&h, "Generating") && !shows(&h, running));
        assert_eq!(h.state().state.history.done_len(), history);
        assert!(tx.send(Err(camcraft_app::commands::CommandError::Machining("late result".into()))).is_err());
    }
}

#[test]
fn undo_and_redo_update_the_cached_status_during_a_retry() {
    let mut h = contour();
    super::super::operation_state::generate_shallow(&mut h);
    refuse(&mut h);
    let _job = start(&mut h);
    assert!(shows(&h, "last run failed"));

    apply(&mut h, CommandKind::Undo);
    assert!(shows(&h, "Generating") && shows(&h, "was up to date"));
    assert!(!shows(&h, "last run failed") && !shows(&h, "See Issues"));
    apply(&mut h, CommandKind::Redo);
    assert!(shows(&h, "Generating") && shows(&h, "last run failed"));
    assert!(shows(&h, "See Issues") && !shows(&h, "was up to date"));
}

#[test]
fn retry_status_stays_with_its_operation_on_switch_and_delete() {
    let mut h = contour();
    let op = {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("seed op");
        model::operation_of(w, &e).expect("definition")
    };
    apply(&mut h, CommandKind::CreateOperation { name: "Contour2".into(), tool: op.tool, src: op.src, params: op.params });
    refuse(&mut h);
    let job = start(&mut h);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour2".into()));
    h.run_steps(3);
    assert!(shows(&h, "Never generated"));
    assert!(!shows(&h, "Generating") && !shows(&h, "last run failed"));
    let reason = "Contour1 could not generate after the selection changed";
    job.send(Err(camcraft_app::commands::CommandError::Machining(reason.into()))).expect("the retry is still listening");
    h.run_steps(3);
    assert!(shows(&h, "Never generated"));
    assert!(h.state().state.error_for(ErrorScope::Operation).is_none(), "the other operation has no inline refusal");
    assert!(h.state().state.status.contains("generation of Contour1 failed - see Issues"));

    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    assert!(shows(&h, "Failed"));
    let _job = start(&mut h);
    assert!(shows(&h, "last run failed"));
    more_menu(&mut h);
    h.get_by_label("Delete operation").click();
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none());
    assert!(!shows(&h, "Generating") && !shows(&h, "last run failed"));

    apply(&mut h, CommandKind::Undo);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    assert!(shows(&h, "Failed"));
    assert!(!shows(&h, "Generating") && !shows(&h, "last run failed"));
    assert!(h.state().state.gen_progress().is_some(), "the old job is still visible in the overlay");
    assert!(h.state().state.generation_rows().of("Contour1").is_none(), "the restored Browser row is idle");
    apply(&mut h, CommandKind::Redo);
    assert!(!shows(&h, "Generating") && !shows(&h, "last run failed"));
}
