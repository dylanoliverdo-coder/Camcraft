//! #6827: the two Toolpath actions, exercised through CamCraft's own shell harness.
//! Gate map: covers ui::egui_app::panes::workflow, ui::gen_batch and ui::gen_worker.

use super::*;
use camcraft_app::operation::{self, OpStatus, Section};
use camcraft_app::schema::Toolpath;
use crate::egui_app::issues_card::{jobs, rows};

const STALE: &str = "Regenerate stale";
const ALL: &str = "Regenerate all";
const BAR: &str = "Regenerate all stale (1)";
const TAB: WorkTab = WorkTab::Ops(Section::Mill2D);

#[test]
fn regenerate_stale_is_disabled_and_explains_why_with_nothing_stale() {
    for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        let mut h = shell_on(width, height, Kind::Mill, TAB);
        let row = drawn(&h);
        let group = row.groups.iter().find(|g| g.title == "Toolpath").expect("Toolpath group");
        for (cmd, label) in [(Cmd::RegenerateStale, STALE), (Cmd::RegenerateAll, ALL)] {
            assert!(group.cmds.contains(&cmd), "{label} belongs to Toolpath");
            let button = h.get_by_role_and_label(Role::Button, label);
            assert!(icon_meshes(&h, button.rect()) > 0, "{label} draws its icon");
            assert_eq!(button.accesskit_node().is_disabled(), cmd == Cmd::RegenerateStale);
            let tip = button.accesskit_node().description().expect("button tip").to_string();
            assert!(!tip.is_empty());
            if cmd == Cmd::RegenerateStale {
                assert_eq!(tip, "No stale operations");
            }
        }
        assert!(h.query_by_label(BAR).is_none());
        h.ctx.all_styles_mut(|s| {
            s.interaction.tooltip_delay = 0.0;
            s.interaction.show_tooltips_only_when_still = false;
        });
        let target = h.get_by_role_and_label(Role::Button, STALE).rect().center();
        h.hover_at(target);
        h.run_steps(4);
        assert!(h.query_by_label("No stale operations").is_some(), "hover explains the disabled action");
    }
}

#[test]
fn a_blank_document_disables_both_regenerate_buttons() {
    let h = narrow_2d_harness(ShellUi::blank());
    for (label, tip) in [(STALE, "No stale operations"), (ALL, "No operations to regenerate")] {
        let button = h.get_by_role_and_label(Role::Button, label);
        assert!(button.accesskit_node().is_disabled());
        assert_eq!(button.accesskit_node().description().expect("reason").to_string(), tip);
    }
}

#[test]
fn ribbon_and_status_share_counts_until_an_edit_undo_or_document_change() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill, TAB);
    let counts = |h: &Harness<'static, ShellUi>| {
        let c = &h.state().state.gen_jobs.counts;
        (c.builds, c.stale)
    };
    let (built, stale) = counts(&h);
    assert_eq!(stale, 0);
    h.run_steps(5);
    assert_eq!(counts(&h), (built, 0));
    super::super::pane_fold::make_stale(&mut h);
    assert_eq!(counts(&h), (built + 1, 1));
    h.run_steps(5);
    assert_eq!(counts(&h), (built + 1, 1));
    // Undo via history so the top entry changes without a document version bump.
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    h.run_steps(3);
    assert_eq!(counts(&h), (built + 2, 0));
    // The second clear changes only the document identity.
    for n in [3, 4] {
        h.state_mut().state.history.clear();
        h.run_steps(3);
        assert_eq!(counts(&h), (built + n, 0));
    }
}

fn status(st: &State, name: &str) -> OpStatus {
    let e = model::find_by_name(&st.world, name).expect("operation");
    operation::status_of(&st.world, &e)
}

fn cache(st: &State) -> Toolpath {
    let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
    model::toolpath_of(&st.world, &e).expect("generated path")
}

fn add_second_contour(st: &mut State) {
    let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
    let op = model::operation_of(&st.world, &e).expect("operation");
    st.run(CommandKind::CreateOperation {
        name: "Contour2".into(),
        tool: op.tool,
        src: op.src,
        params: op.params,
    });
    assert_eq!(status(st, "Contour2"), OpStatus::Never);
}

#[test]
fn ribbon_and_status_bar_queue_the_same_stale_only_command() {
    for label in [STALE, BAR] {
        let mut shell = ShellUi::seeded();
        let st = &mut shell.state;
        add_second_contour(st);
        let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
        let mut params = model::operation_of(&st.world, &e).expect("operation").params;
        if let OpParams::Contour { plunge_feed, .. } = &mut params {
            *plunge_feed = 150.0;
        }
        st.run(CommandKind::EditOperationParams { name: "Contour1".into(), params });
        assert_eq!(status(st, "Contour1"), OpStatus::Stale);
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame_undrained, shell);
        panes::select_tab(&mut h.state_mut().state, TAB);
        h.run_steps(3);
        assert!(!h.get_by_role_and_label(Role::Button, STALE).accesskit_node().is_disabled());
        h.get_by_role_and_label(Role::Button, label).click();
        h.run_steps(2);
        let st = &mut h.state_mut().state;
        assert_eq!(st.pending.iter().filter(|c| matches!(c, CommandKind::RegenerateAll)).count(), 1);
        st.settle();
        assert_eq!(status(st, "Contour1"), OpStatus::Ok);
        assert_eq!(status(st, "Contour2"), OpStatus::Never, "only stale operations");
        h.run_steps(2);
        assert!(h.query_by_label(BAR).is_none());
        assert!(h.get_by_role_and_label(Role::Button, STALE).accesskit_node().is_disabled());
    }
}

#[test]
fn regenerate_all_click_rebuilds_a_clean_path_and_undo_restores_the_batch() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill, TAB);
    let st = &mut h.state_mut().state;
    add_second_contour(st);
    // The stamped inputs are unchanged. Only a fresh generation can
    // replace this shortened cached path with all the original moves.
    let full = cache(st);
    let mut short = full.path.clone();
    short.moves.truncate(1);
    let old = Toolpath::new(short, full.warnings.clone());
    let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
    e.entity_view(&st.world).set(old.clone());
    assert_ne!(old, full);
    assert_eq!(status(st, "Contour1"), OpStatus::Ok);
    st.gen_jobs.background = true;
    let before = st.history.done_len();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, ALL).click();
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    st.settle();
    assert_eq!(cache(st), full, "{}", st.status);
    assert_eq!(status(st, "Contour2"), OpStatus::Ok);
    assert_eq!(st.history.done_len(), before + 1);
    st.run(CommandKind::Undo);
    assert_eq!(cache(st), old);
    assert_eq!(status(st, "Contour2"), OpStatus::Never);
}

#[test]
fn jobs_cancel_of_regenerate_all_keeps_paths_and_history() {
    let mut shell = ShellUi::seeded();
    let st = &mut shell.state;
    add_second_contour(st);
    let before = (cache(st), st.history.done_len(), st.doc_version);
    st.gen_jobs.background = true;
    st.regenerate_program();
    assert!(st.gen_jobs.batch.is_some());
    let progress = st.gen_progress().expect("progress before the next poll");
    assert!(progress.label.contains("Contour1"), "{progress:?}");
    jobs::apply(st, jobs::JobAsk::CancelRunning);
    st.settle();
    assert!(!st.gen_jobs.busy());
    assert!(st.status.contains("cancelled"), "{}", st.status);
    assert_eq!((cache(st), st.history.done_len(), st.doc_version), before);
    assert_eq!(status(st, "Contour2"), OpStatus::Never);
}

#[test]
fn a_late_regenerate_all_result_cannot_overwrite_an_edit() {
    let mut shell = ShellUi::seeded();
    let st = &mut shell.state;
    let before = cache(st);
    st.gen_jobs.background = true;
    st.regenerate_program();
    assert!(st.gen_jobs.batch.is_some());
    let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
    let mut params = model::operation_of(&st.world, &e).expect("operation").params;
    if let OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 2.5;
    }
    st.run(CommandKind::EditOperationParams { name: "Contour1".into(), params });
    let edited = st.history.done_len();
    st.settle();
    assert_eq!(st.history.done_len(), edited);
    assert_eq!(cache(st), before);
    assert_eq!(status(st, "Contour1"), OpStatus::Stale);
    assert!(st.status.contains("discarded"), "{}", st.status);
}

#[test]
fn regenerate_all_reports_each_refused_operation_by_name() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill, TAB);
    let st = &mut h.state_mut().state;
    add_second_contour(st);
    let before = cache(st);
    st.run(CommandKind::DeleteByName("EM-0600-4FL".into()));
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, ALL).click();
    h.run_steps(3);
    let st = &h.state().state;
    let (_, msg) = st.feedback.as_ref().expect("visible refusal");
    let issues = rows::collect(st);
    for name in ["Contour1", "Contour2"] {
        assert!(msg.contains(name), "{name} missing from {msg}");
        let issue = issues.iter().find(|r| r.operation() == Some(name)).expect("Issues row");
        assert!(issue.cause.contains("EM-0600-4FL"), "{}", issue.cause);
    }
    assert_eq!(cache(st), before);
    assert_eq!(status(st, "Contour2"), OpStatus::Never);
}

#[test]
fn regenerate_all_is_queued_not_run_mid_frame_and_retires_an_old_refusal() {
    let mut shell = ShellUi::seeded();
    let st = &mut shell.state;
    st.gen_jobs.background = false;
    st.refuse(crate::state::ErrorScope::Operation, "an old refusal".into());
    let before = st.history.done_len();
    panes::run_cmd(Cmd::RegenerateAll, st);
    assert_eq!(st.history.done_len(), before, "nothing runs mid-frame");
    assert_eq!(st.pending.iter().filter(|c| matches!(c, CommandKind::RegenerateProgram)).count(), 1);
    st.settle();
    assert_eq!(st.history.done_len(), before + 1);
    assert!(st.feedback.is_none(), "{:?}", st.feedback);
}
