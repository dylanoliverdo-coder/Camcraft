//! #5504 (revD slice 10b): the Jobs tab of the Issues card. A running
//! generation is one row with its live percent and Cancel; Cancel stops it
//! with the #4444 cancel flag and the old path stays; a waiting job's
//! Cancel takes it out of the queue; the header and the folded pill show
//! the running job. The seed's Contour1 is refused by the post, so its
//! Jobs tab always has that standing row (`jobs_agree` walks the states).
//! Gate map: covers ui::egui_app::issues_card (jobs), ui::gen_worker (ended)
//! and ui::egui_app::workspace (issues_fold).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::atomic::Ordering;
use std::sync::mpsc;

use super::super::pane_fold::{chip_texts, seeded};
use super::super::structural::painted;
use super::*;
use crate::egui_app::issues_card::jobs::{self, CANCEL, JobKind};
use crate::gen_worker::ended::JobEnd;

type Sender = mpsc::Sender<Result<camcraft_app::commands::GenerateOperation, camcraft_app::commands::CommandError>>;

/// Start a fake running job of Contour1 at 25 %, then open the Jobs tab.
/// The sender keeps the job running while the test holds it.
fn running_on_jobs_tab(h: &mut H) -> (std::sync::Arc<std::sync::atomic::AtomicBool>, Sender) {
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let (flag, progress) = h.state().state.gen_jobs.running_handles().expect("a running job");
    progress.add_total(4);
    progress.add_steps(1);
    // The pill's line grows with the job: let it settle before the click.
    h.run_steps(3);
    open_card(h);
    h.get_by_label("Jobs 1 \u{b7} 1 refused").click();
    h.run_steps(3);
    (flag, tx)
}

#[test]
fn a_running_generation_shows_one_job_row_with_cancel() {
    let mut h = seeded();
    let _job = running_on_jobs_tab(&mut h);
    let rows = jobs::collect(&h.state().state);
    let running: Vec<_> = rows.iter().filter(|r| matches!(r.kind, JobKind::Running(_))).collect();
    assert_eq!(running.len(), 1, "one running row: {rows:?}");
    assert!(matches!(&running[0].kind, JobKind::Running(p) if p.percent == Some(25) && p.name == "Contour1"), "{rows:?}");
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t.contains("running")), "the row says running: {texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("Contour1") && t.contains("25 %")), "the row shows the percent: {texts:?}");
    let cancel = h.get_by_label(CANCEL).rect();
    let card = h.state().dock.rect_of(&Tab::Issues).expect("the card is open");
    assert!(card.contains_rect(cancel), "Cancel {cancel:?} is whole in the card {card:?}");
}

#[test]
fn cancel_in_the_row_stops_the_generation() {
    let mut h = seeded();
    let (flag, _tx) = running_on_jobs_tab(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label(CANCEL).click();
    h.run_steps(3);
    assert!(flag.load(Ordering::Relaxed), "the worker's cancel flag is set (#4444)");
    assert!(h.state().state.gen_progress().is_none(), "nothing runs any more");
    assert_eq!(h.state().state.history.done_len(), done, "no history entry: the old path stays");
    let rows = jobs::collect(&h.state().state);
    assert!(
        rows.iter().any(|r| r.name == "Contour1" && matches!(r.kind, JobKind::Ended(JobEnd::Cancelled, _))),
        "the row shows the cancelled end: {rows:?}"
    );
    assert!(h.state().state.status.contains("cancelled"), "the status line says it: {}", h.state().state.status);
}

#[test]
fn a_waiting_jobs_cancel_takes_it_out_of_the_queue_and_the_running_job_goes_on() {
    let mut h = seeded();
    let (flag, _tx) = running_on_jobs_tab(&mut h);
    h.state_mut().state.gen_jobs.queue_with("Waiting1");
    h.run_steps(3);
    assert!(h.query_by_label("Jobs 2 \u{b7} 1 refused").is_some(), "the tab counts the waiting job");
    let cancels = h.get_all_by_label(CANCEL).collect::<Vec<_>>();
    assert_eq!(cancels.len(), 2, "a Cancel for each job");
    cancels[1].click();
    h.run_steps(3);
    assert!(h.state().state.gen_jobs.queued().is_empty(), "the waiting job left the queue");
    assert!(!flag.load(Ordering::Relaxed), "the running job goes on");
    assert!(h.state().state.gen_progress().is_some());
}

#[test]
fn the_header_and_the_folded_pill_show_the_running_job() {
    let mut h = seeded();
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let (_, progress) = h.state().state.gen_jobs.running_handles().expect("a running job");
    progress.add_total(2);
    progress.add_steps(1);
    h.run_steps(3);
    let texts = chip_texts(&h, &Tab::Issues);
    assert!(texts.iter().any(|t| t.contains("Generating Contour1 50 %")), "the pill shows the job: {texts:?}");
    let line = texts.iter().find(|t| t.contains("Generating")).cloned().unwrap_or_default();
    let (failed, job) = (line.find("1 stops the post"), line.find("Generating"));
    assert!(failed.is_some() && failed < job, "the counts come first, so a cut never hides a failure: {line}");
    open_card(&mut h);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    // Flow slices 22 and 24: the running job's meter is in the status strip, and its row in the card.
    assert!(texts.iter().any(|t| t.starts_with("Generating Contour1")), "the strip shows the job: {texts:?}");
    drop(tx);
}

/// The row Cancel stops only the running job: the waiting jobs go on (the
/// overlay's Cancel, `abandon`, drops them; this one does not).
#[test]
fn the_row_cancel_keeps_the_queue_and_the_next_job_starts() {
    let mut h = seeded();
    let (flag, _tx) = running_on_jobs_tab(&mut h);
    h.state_mut().state.gen_jobs.queue_with("Contour1");
    jobs::apply(&mut h.state_mut().state, jobs::JobAsk::CancelRunning);
    let st = &h.state().state;
    assert!(flag.load(Ordering::Relaxed), "the running job's cancel flag is set");
    assert_eq!(st.gen_jobs.queued(), ["Contour1"], "the queue is kept");
    let done = st.history.done_len();
    h.run_steps(1);
    let st = &h.state().state;
    assert!(st.gen_jobs.queued().is_empty(), "the waiting job left the queue");
    let started = st.gen_progress().is_some_and(|p| p.name == "Contour1");
    assert!(started || st.history.done_len() > done, "the waiting job started (or already landed): {}", st.status);
    h.state_mut().state.gen_jobs.abandon();
}

/// After the row Cancel, a result that still arrives has no listener: it
/// writes no history entry, adds no failed row and leaves the status line.
#[test]
fn a_late_result_after_the_row_cancel_lands_nothing() {
    let mut h = seeded();
    let staged = camcraft_app::commands::StagedGeneration::new(&h.state().state.world, "Contour1").expect("the seed stages");
    let (_flag, tx) = running_on_jobs_tab(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label(CANCEL).click();
    h.run_steps(2);
    let status = h.state().state.status.clone();
    assert!(status.contains("cancelled"), "{status}");
    assert!(tx.send(staged.finish()).is_err(), "a late success has no listener");
    let err = camcraft_app::commands::CommandError::Machining("Contour1: late".into());
    assert!(tx.send(Err(err)).is_err(), "a late failure has no listener");
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.history.done_len(), done, "no history entry");
    assert_eq!(st.status, status, "the status line is unchanged");
    assert!(st.gen_jobs.lost().is_empty(), "no failure kept: {:?}", st.gen_jobs.lost());
    let rows = jobs::collect(st);
    let failed = rows.iter().filter(|r| matches!(&r.kind, JobKind::Standing(s) if s.end == JobEnd::Failed)).count();
    assert_eq!(failed, 0, "no failed row: {rows:?}");
}

/// The Jobs Cancel of a running "Regenerate all" uses the batch's own
/// cancel: the batch ends and nothing is written.
#[test]
fn the_jobs_cancel_of_a_running_batch_uses_the_batch_cancel() {
    let mut h = seeded();
    super::super::pane_fold::make_stale(&mut h);
    let st = &mut h.state_mut().state;
    st.gen_jobs.background = true;
    let before = st.history.done_len();
    st.regenerate_all();
    assert!(st.gen_jobs.batch.is_some(), "the batch runs on the worker");
    jobs::apply(st, jobs::JobAsk::CancelRunning);
    assert!(!st.gen_jobs.busy(), "the batch ended");
    assert!(st.status.contains("regenerate all cancelled"), "{}", st.status);
    st.settle();
    assert_eq!(st.history.done_len(), before, "nothing was written");
}

/// At 1024 the folded pill is narrow: the kit's pill does not cut its text,
/// so the pill drops the job's words and keeps the failed count whole.
#[test]
fn a_narrow_pill_drops_the_job_and_keeps_the_failed_count() {
    let mut h = Harness::builder().with_size(Vec2::new(1024.0, 640.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.state_mut().state.pending.push_back(CommandKind::RenameOperation {
        name: "Contour1".into(),
        label: "Outer wall roughing with a long name".into(),
    });
    h.run_steps(4);
    let pill = super::pill::issues_pill(&h).expect("the Issues pill");
    let counts = crate::egui_app::issues_card::rows::Counts::of(&h.state().state).text();
    assert!(counts.starts_with("1 stops the post"), "the seed's count: {counts}");
    let texts = chip_texts(&h, &Tab::Issues).join(" ");
    assert!(texts.contains(&counts), "the counts stay whole in the pill: {texts}");
    assert!(!texts.contains("Generating"), "the job's words are dropped, not cut: {texts}");
    let view = h.state().dock.rect_of(&Tab::Viewport).expect("the view's room");
    assert!(view.contains_rect(pill), "the pill {pill:?} stays inside the view {view:?}");
    drop(tx);
}

/// Flow slice 24 (D3): one list, no tab row. The issue rows, the job that
/// runs and the checks stand in the card at once, under the counts in words.
#[test]
fn the_card_is_one_list_with_its_running_jobs_its_issues_and_its_checks() {
    let mut h = seeded();
    let (tx, rx) = mpsc::channel::<Result<camcraft_app::commands::GenerateOperation, camcraft_app::commands::CommandError>>();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(3);
    open_card(&mut h);
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t.contains("stop the post") || t.contains("stops the post")), "the counts in words: {texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("Jobs ")), "the running job heads the list: {texts:?}");
    crate::egui_app::issues_card::CardTab::Checks.set_open(&h.ctx);
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t.starts_with("Checks")), "the checks at the end of the list: {texts:?}");
    assert!(h.get_by_label(CANCEL).rect().is_positive(), "the running job's Cancel is in the list");
    drop(tx);
}
