//! #2257: while a toolpath generates, a progress overlay lies over the
//! viewport with the operation's name, and a Cancel button; it goes when
//! the job lands, is refused or is cancelled. A result whose operation
//! changed while it generated is discarded, named. The worker's result
//! arrives here through a channel the test holds, so no frame races a
//! real generator.
//!
//! "Regenerate all stale" runs on the same worker, in rounds
//! (`ui::gen_batch`), so a large job does not freeze the window.
//!
//! Gate map: covers ui::gen_worker, ui::gen_batch, ui::egui_app::view_notices, ui::state.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::mpsc;

use camcraft_app::commands::{CommandError, GenerateOperation};
use camcraft_app::operation;

use super::super::view_notices::CANCEL;
use super::structural::painted;
use super::*;
use crate::gen_worker::{GenProgress, overlay_text};

fn overlay(h: &Harness<'static, ShellUi>) -> Option<(String, egui::Pos2)> {
    // The card's row ends in its seconds; the op page's line does not.
    painted(h).into_iter().find(|(t, _)| t.starts_with("Generating ") && t.ends_with(" s"))
}

fn ready(h: &Harness<'static, ShellUi>) -> GenerateOperation {
    GenerateOperation::new(&h.state().state.world, "Contour1").expect("the seed generates")
}

fn status(h: &Harness<'static, ShellUi>) -> String {
    h.state().state.status.clone()
}

#[test]
fn the_overlay_names_the_running_operation_and_goes_when_it_lands() {
    let mut h = shell_harness();
    h.run();
    assert!(overlay(&h).is_none(), "no overlay at rest");
    let done = ready(&h);
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(2);
    let (text, at) = overlay(&h).expect("the overlay shows while the job runs");
    assert!(text.starts_with("Generating Contour1 - "), "{text}");
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    assert!(at.x >= x0 && at.x <= x1 && at.y >= y0 && at.y <= y1, "it lies over the viewport: {at:?}");
    assert!(h.query_by_label(CANCEL).is_some(), "the Cancel button is there");
    let _ = tx.send(Ok(done));
    h.run_steps(2);
    assert!(overlay(&h).is_none(), "the overlay goes when the job lands");
    assert!(h.query_by_label(CANCEL).is_none());
    assert!(status(&h).contains("Contour1"), "{}", status(&h));
    assert!(!h.state().state.gen_jobs.busy());
}

#[test]
fn a_refusal_ends_the_overlay_and_keeps_its_message() {
    let mut h = shell_harness();
    h.run();
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(2);
    assert!(overlay(&h).is_some());
    let _ = tx.send(Err(CommandError::Machining("Contour1: the test refuses it".into())));
    h.run_steps(2);
    assert!(overlay(&h).is_none(), "a refusal ends the overlay");
    let said = status(&h);
    // #5887: a stored failure is told in the Issues card; the bar points there.
    assert!(said.contains("Contour1 failed - see Issues") && !said.contains("the test refuses it"), "{said}");
}

#[test]
fn cancel_ends_the_overlay_and_drops_the_result() {
    let mut h = shell_harness();
    h.run();
    let before = h.state().state.history.done_len();
    let done = ready(&h);
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(2);
    h.get_by_label(CANCEL).click();
    h.run_steps(2);
    assert!(overlay(&h).is_none(), "Cancel ends the overlay");
    assert!(status(&h).contains("generation of Contour1 cancelled"), "{}", status(&h));
    // A worker that still finishes lands nothing.
    assert!(tx.send(Ok(done)).is_err(), "nobody listens after Cancel");
    h.run_steps(2);
    assert_eq!(h.state().state.history.done_len(), before, "no history entry");
}

#[test]
fn a_result_for_an_operation_edited_meanwhile_is_discarded() {
    let mut h = shell_harness();
    h.run();
    let done = ready(&h);
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let mut params = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
        model::operation_of(&st.world, &e).expect("op").params.clone()
    };
    if let OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 2.5;
    }
    h.state_mut().state.pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params: params.clone() });
    h.run();
    let edited = h.state().state.history.done_len();
    let _ = tx.send(Ok(done));
    h.run_steps(2);
    assert!(status(&h).contains("generation of Contour1 discarded"), "{}", status(&h));
    assert_eq!(h.state().state.history.done_len(), edited, "the old result wrote nothing");
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert_eq!(model::operation_of(&st.world, &e).expect("op").params, params, "the edit stands");
}

#[test]
fn background_generation_lands_the_same_toolpath() {
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    st.gen_jobs.background = true;
    st.pending.push_back(CommandKind::ClearToolpath("Contour1".into()));
    st.drain_actions();
    st.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    st.settle();
    assert!(!st.gen_jobs.busy(), "settle waits for the worker");
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert!(model::toolpath_of(&st.world, &e).is_some(), "the worker's path landed: {}", st.status);
}

/// Make the seed's Contour1 Stale: a stepdown edit after its generation.
pub(super) fn stale_contour(st: &mut crate::state::State) {
    let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
    let mut params = model::operation_of(&st.world, &e).expect("op").params.clone();
    if let OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 2.5;
    }
    st.pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params });
    st.drain_actions();
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert_eq!(operation::status_of(&st.world, &e), operation::OpStatus::Stale, "the edit makes it stale");
}

/// The bug: "Regenerate all stale" ran every generator on the UI thread,
/// so a large job froze the window. In the interactive app it now runs on
/// the worker; the click returns at once with the batch running, and the
/// overlay names it.
#[test]
fn regenerate_all_runs_on_the_worker_and_the_click_returns_at_once() {
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    stale_contour(st);
    st.gen_jobs.background = true;
    let before = st.history.done_len();
    st.regenerate_all();
    assert!(st.gen_jobs.busy(), "the batch runs on the worker, not in the click");
    assert_eq!(st.history.done_len(), before, "nothing is written until the batch lands");
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert_eq!(operation::status_of(&st.world, &e), operation::OpStatus::Stale, "the world is untouched meanwhile");
    let progress = st.gen_progress().expect("the overlay shows the batch");
    // #7422: the worker reports its own percentage and step count while
    // this runs; pin the parts the test controls, not how far it is.
    let fixed = GenProgress { secs: 0.0, percent: None, steps: 0, ..progress };
    assert_eq!(overlay_text(&fixed), "Generating Contour1 - 0 finished, round 1 - 0 s");
    st.settle();
    assert!(!st.gen_jobs.busy(), "settle waits for the batch");
    assert_eq!(st.history.done_len(), before + 1, "the batch lands as one undo step");
    assert_eq!(st.status, "regenerated 1 operation(s)");
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert_eq!(operation::status_of(&st.world, &e), operation::OpStatus::Ok);
}

#[test]
fn cancel_drops_a_running_regenerate_all() {
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    stale_contour(st);
    st.gen_jobs.background = true;
    let before = st.history.done_len();
    st.regenerate_all();
    assert!(st.gen_jobs.busy());
    st.cancel_generation();
    assert!(!st.gen_jobs.busy(), "Cancel ends the batch");
    assert!(st.status.contains("regenerate all cancelled"), "{}", st.status);
    st.settle();
    assert_eq!(st.history.done_len(), before, "a cancelled batch writes nothing");
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert_eq!(operation::status_of(&st.world, &e), operation::OpStatus::Stale, "the old path stays");
}

#[test]
fn the_overlay_text_shows_the_percentage_or_the_step() {
    let base = GenProgress { label: "Adaptive1".into(), index: 1, total: 1, secs: 3.2, ..GenProgress::default() };
    let pct = GenProgress { percent: Some(20), steps: 4, ..base.clone() };
    assert_eq!(overlay_text(&pct), "Generating Adaptive1 - 20 % - 3 s");
    let steps = GenProgress { steps: 7, ..base };
    assert_eq!(overlay_text(&steps), "Generating Adaptive1 - step 7 - 3 s");
}

#[test]
fn the_overlay_text_counts_a_batch() {
    let one = GenProgress { label: "Adaptive1".into(), index: 1, total: 1, secs: 3.2, ..GenProgress::default() };
    assert_eq!(overlay_text(&one), "Generating Adaptive1 - 3 s");
    let many = GenProgress { index: 2, total: 5, ..one };
    assert_eq!(overlay_text(&many), "Generating Adaptive1 (2 of 5) - 3 s");
}

#[test]
fn one_search_for_each_job_and_a_rename_shows_without_another() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let before = crate::gen_worker::label_lookups();
    h.run_steps(10);
    for _ in 0..100 {
        let _ = h.state().state.gen_progress();
    }
    assert_eq!(crate::gen_worker::label_lookups() - before, 1, "one search for the job, none for each repaint");
    h.state_mut().state.pending.push_back(CommandKind::RenameOperation { name: "Contour1".into(), label: "Outer wall".into() });
    h.run_steps(10);
    assert_eq!(crate::gen_worker::label_lookups() - before, 1, "a rename needs no new search");
    let (text, _) = overlay(&h).expect("the overlay shows while the job runs");
    assert!(text.starts_with("Generating Outer wall - "), "the rename shows at once: {text}");
}

#[test]
fn a_deleted_operation_shows_its_name_and_no_dead_entity_is_read() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.state_mut().state.pending.push_back(CommandKind::RenameOperation { name: "Contour1".into(), label: "Outer wall".into() });
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(2);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none(), "the op is gone");
    let (text, _) = overlay(&h).expect("the overlay stays while the job runs");
    assert!(text.starts_with("Generating Contour1 - "), "the name, not the dead label: {text}");
}

/// #5962 slice 6: the status band's ink is measured against the colour that is
/// really behind it on the Properties card: a rendered shell, one pixel beside
/// the band, equals the kit's toolbar colour (the card's fill) in both built-in tables.
#[test]
fn the_properties_card_behind_the_band_is_the_kit_toolbar_colour() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    for (name, theme) in [("dark", "dark"), ("light", "light")] {
        let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.run_steps(3);
        super::operation_state::generate_shallow(&mut h);
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
        h.run_steps(4);
        let want = solidcraft_theme::Tokens::get().toolbar;
        let img = h.render().expect("render");
        // Left of the band, inside the card, level with the band's word row.
        let px = img.get_pixel(972, 235).0;
        let [r, g, b] = [want.r(), want.g(), want.b()];
        let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(near(px[0], r) && near(px[1], g) && near(px[2], b), "{name}: the card pixel is {px:?}, the toolbar colour is {want:?}");
    }
}
