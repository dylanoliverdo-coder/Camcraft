//! #2181 / #2192 review: the structural twin of the transport row for
//! the stock removal calculated before playback. The row is drawn and
//! read back through AccessKit: the progress text and a Cancel that
//! works while the calculation runs, the "incomplete" text without
//! Cancel after it stopped, and no row when it is done or not asked.
//! The shell case draws the row from a live playback worker. #3315: a
//! hidden Stock row is said under the transport. #5741: a truncated
//! replay timeline is said under it too.
//! Provenance: our own tests over our own transport row; no HSMWorks
//! material involved.

use egui_kittest::kittest::NodeT;

use super::*;

use camcraft_app::stock_play::Precalc;

use crate::play_precalc::{precalc_row, CANCEL};
use crate::state::Sim;

/// The row alone, over a fixed state; the count is Cancel's clicks.
fn row(p: Precalc) -> Harness<'static, (Precalc, usize)> {
    Harness::builder().with_size(Vec2::new(900.0, 60.0)).build_ui_state(
        |ui, st: &mut (Precalc, usize)| {
            if precalc_row(ui, &st.0) {
                st.1 += 1;
            }
        },
        (p, 0),
    )
}

#[test]
fn the_running_row_shows_progress_and_its_cancel_works() {
    let mut h = row(Precalc::Running { done: 50, total: 200 });
    h.run();
    assert!(
        h.query_by_label_contains("Calculating the stock removal: 25%").is_some(),
        "the row says the progress"
    );
    let cancel = h.get_by_role_and_label(egui::accesskit::Role::Button, CANCEL);
    assert!(!cancel.accesskit_node().is_disabled(), "Cancel is enabled while the calculation runs");
    cancel.click();
    h.run();
    assert_eq!(h.state().1, 1, "one click on Cancel is one cancel");
}

#[test]
fn the_incomplete_row_says_so_and_has_no_cancel() {
    let mut h = row(Precalc::Incomplete { done: 100, total: 200, why: "cancelled".into() });
    h.run();
    assert!(
        h.query_by_label_contains("Stock removal incomplete (cancelled at 50%)").is_some(),
        "the row says the calculation is incomplete, and why"
    );
    assert!(h.query_by_label(CANCEL).is_none(), "nothing runs: nothing to cancel");
}

#[test]
fn no_row_when_the_calculation_is_done_or_not_asked() {
    for p in [Precalc::Off, Precalc::Ready { keys: 4, bytes: 1, stride: 64, secs: 0.5 }] {
        let mut h = row(p.clone());
        h.run();
        assert!(h.query_by_label_contains("Calculating").is_none(), "{p:?}: no progress text");
        assert!(h.query_by_label_contains("Stock removal").is_none(), "{p:?}: no incomplete text");
        assert!(h.query_by_label(CANCEL).is_none(), "{p:?}: no Cancel");
    }
}

/// The row the shell draws under the transport: present exactly while
/// the live worker has something to say, and its Cancel ends the run.
#[test]
fn the_shell_draws_the_row_from_the_live_worker() {
    let mut h = shell_harness();
    h.state_mut().state.sim = Some(Sim { t: 0.0, playing: false, speed: 1.0 });
    crate::actions::ensure_field_view(&mut h.state_mut().state);
    assert!(h.state().state.field_play.is_some(), "the transport starts a worker: {}", h.state().state.status);
    h.run_steps(2);
    // The calculation may finish before the first frame: then it is a
    // whole store, and the row is gone.
    let running = h.state().state.field_play.as_ref().is_some_and(|w| matches!(w.precalc(), Precalc::Running { .. }));
    if running && let Some(cancel) = h.query_by_label(CANCEL) {
        cancel.click();
        h.run_steps(2);
    }
    let t0 = std::time::Instant::now();
    let p = loop {
        let p = h.state().state.field_play.as_ref().map_or(Precalc::Off, |w| w.precalc());
        if !matches!(p, Precalc::Running { .. }) || t0.elapsed() > std::time::Duration::from_secs(120) {
            break p;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    h.run_steps(2);
    match &p {
        Precalc::Ready { .. } => {
            assert!(h.query_by_label_contains("Calculating").is_none(), "a finished calculation has no row");
            assert!(h.query_by_label_contains("Stock removal").is_none(), "a finished calculation has no row");
        }
        Precalc::Incomplete { why, .. } => {
            assert_eq!(why, "cancelled", "only the Cancel click stops this calculation");
            assert!(h.query_by_label_contains("Stock removal incomplete (cancelled").is_some(), "the shell says so");
        }
        p => panic!("the calculation ends: {p:?}"),
    }
    assert!(h.query_by_label(CANCEL).is_none(), "{p:?}: no Cancel once the calculation ended");
}

/// #3315: Simulate with the Stock row hidden draws no stock body. The
/// line under the transport says why, in plain words, and goes when the
/// stock is shown again.
#[test]
fn a_hidden_stock_is_said_under_the_transport() {
    use crate::play_precalc::STOCK_HIDDEN_NOTE;
    let mut h = shell_harness();
    h.run_steps(2);
    h.state_mut().state.sim = Some(Sim { t: 0.0, playing: false, speed: 1.0 });
    h.run_steps(2);
    assert!(h.query_by_label(STOCK_HIDDEN_NOTE).is_none(), "a shown stock needs no note");
    operation_context_menu::from_setup_menu(&mut h, "Stock and work zero", "Hide stock");
    h.run_steps(2);
    assert!(h.state().state.active_stock_hidden());
    assert!(h.query_by_label(STOCK_HIDDEN_NOTE).is_some(), "the transport says the stock is hidden");
    // Plain English: it names the menu item and no G-code word.
    for word in ["G0", "G1", "M3", "voxel"] {
        assert!(!STOCK_HIDDEN_NOTE.contains(word), "{word} in {STOCK_HIDDEN_NOTE:?}");
    }
    assert!(STOCK_HIDDEN_NOTE.contains("Show stock") && STOCK_HIDDEN_NOTE.contains("Browser"));
    operation_context_menu::from_setup_menu(&mut h, "Stock and work zero", "Show stock");
    h.run_steps(2);
    assert!(h.query_by_label(STOCK_HIDDEN_NOTE).is_none(), "the note goes with the hidden stock");
    // No transport, no note: the line belongs to the simulation.
    operation_context_menu::from_setup_menu(&mut h, "Stock and work zero", "Hide stock");
    h.state_mut().state.sim = None;
    h.run_steps(2);
    assert!(h.query_by_label(STOCK_HIDDEN_NOTE).is_none(), "no note outside the simulation");
}

/// A one-move timeline of positive length (#5741), truncated or not.
fn one_move_script(truncated: bool) -> camcraft_app::sim::Script {
    use camcraft_app::cl::{Move, MoveKind, Toolpath};
    use camcraft_app::geometry::Point3;
    let mut tp = Toolpath::default();
    tp.moves.push(Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 5.0), Point3::new(30.0, 0.0, 5.0), Some(500.0)));
    let mut sc = camcraft_app::sim::script([("Face1", &tp)], &camcraft_app::sim::Traverse::default());
    sc.truncated = truncated;
    sc
}

/// #5741: a truncated timeline that still plays (not empty, positive
/// length) says that the replay is cut short; an intact one does not.
#[test]
fn a_truncated_timeline_says_the_replay_is_incomplete() {
    use crate::play_precalc::{truncated_note, truncated_row, TRUNCATED_NOTE};
    for truncated in [true, false] {
        let sc = one_move_script(truncated);
        assert!(!sc.is_empty() && sc.total > 0.0, "a playable timeline");
        let mut h = Harness::builder()
            .with_size(Vec2::new(900.0, 60.0))
            .build_ui_state(|ui, sc: &mut camcraft_app::sim::Script| truncated_row(ui, sc), sc);
        h.run();
        let shown = h.query_by_label(TRUNCATED_NOTE).is_some();
        assert_eq!(shown, truncated, "the note shows exactly on a truncated timeline");
        assert_eq!(truncated_note(h.state()).is_some(), truncated);
    }
    // Empty and truncated (nothing fitted) says it too.
    let empty = camcraft_app::sim::Script { truncated: true, ..Default::default() };
    assert_eq!(truncated_note(&empty), Some(TRUNCATED_NOTE));
    assert!(TRUNCATED_NOTE.contains("incomplete"), "{TRUNCATED_NOTE:?}");
}

/// #5741: the shell's transport carries no truncation note over an
/// intact timeline.
#[test]
fn the_shell_transport_has_no_truncation_note_on_an_intact_timeline() {
    use crate::play_precalc::TRUNCATED_NOTE;
    let mut h = shell_harness();
    h.run_steps(2);
    h.state_mut().state.sim = Some(Sim { t: 0.0, playing: false, speed: 1.0 });
    h.run_steps(2);
    assert!(h.query_by_label(TRUNCATED_NOTE).is_none(), "an intact timeline is not called incomplete");
}

/// #5741 over the playback card (#5506): the shell says a truncated
/// timeline one time, in the strip above the view - for a playable
/// prefix and for an empty timeline alike - and the card repeats it in
/// no words of its own.
#[test]
fn the_shell_says_a_truncated_timeline_one_time_above_the_card() {
    use crate::play_precalc::TRUNCATED_NOTE;
    let empty = camcraft_app::sim::Script { truncated: true, ..Default::default() };
    for (case, sc) in [("playable", one_move_script(true)), ("empty", empty)] {
        let mut h = shell_harness();
        h.run_steps(2);
        let st = &mut h.state_mut().state;
        st.sim_script_cache = Some((st.doc_version, std::sync::Arc::new(sc)));
        st.sim = Some(Sim { t: 0.0, playing: false, speed: 1.0 });
        h.run_steps(2);
        assert_eq!(h.query_all_by_label(TRUNCATED_NOTE).count(), 1, "{case}: the note shows one time");
        assert!(h.query_by_label_contains("timeline truncated").is_none(), "{case}: the card has no second message");
        assert!(h.query_by_label("nothing to run").is_none(), "{case}: a truncated timeline is not called empty");
        // The card is there: the note is in the strip, not instead of it.
        assert!(h.query_by_label(crate::egui_app::playback_card::STOP).is_some(), "{case}: the card draws");
    }
}

/// The walk of 22 Dec: Simulate names what it plays and each operation of
/// the setup that it leaves out, with that operation's state word; a run
/// that plays every operation says nothing.
#[test]
fn the_run_names_the_operations_it_leaves_out() {
    use crate::play_precalc::skipped_note;
    let h = super::pane_fold::seeded();
    let st = &h.state().state;
    let names: Vec<String> = camcraft_app::setup::operation_order(&st.world).into_iter().map(|(n, _)| n).collect();
    assert!(names.iter().any(|n| n == "Contour1"), "the seed has Contour1: {names:?}");
    let none = camcraft_app::sim::Script::default();
    let note = skipped_note(st, &none).expect("an empty run leaves the operations out");
    assert!(note.starts_with("Simulating nothing; not in the run: Contour1 ("), "{note}");
    let all = camcraft_app::sim::Script { ops: names, ..Default::default() };
    assert_eq!(skipped_note(st, &all), None, "every operation plays: no line");
}
