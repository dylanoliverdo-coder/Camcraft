//! #6372: the playback card states the Z the POSTED program reads, in the
//! frame of the current operation's own setup, with the work offset, the
//! deepest cut of that operation and the Fixture verdict. The painted label
//! is matched whole. The numbers are built from the world Z of the script
//! and an origin set by hand, never from the readout's own functions; the
//! law itself is pinned against real G-code in `crates/app/tests/one_wcs.rs`.
//! Provenance: our own tests over our own playback card.

use super::*;

use camcraft_app::commands::SetWcsOrigin;
use camcraft_app::schema::Location;
use camcraft_app::units::len;

use crate::egui_app::issues_card::checks::Check;
use crate::state::CommandKind;

const FIXTURE: &str = "Fixture did not run (no bodies)"; // the seeded document has no machine and no fixture

fn mm(z: f64) -> String {
    len(z, Unit::Millimeters, 3)
}

fn origin_z(h: &mut Harness<'static, ShellUi>, z: f64) {
    let st = &mut h.state_mut().state;
    let at = Location { pos: Point3::new(0.0, 0.0, z), ..Location::default() };
    st.history.execute(&st.world, SetWcsOrigin::new(&st.world, at).expect("place the WCS"));
}

fn run_cmd(h: &mut Harness<'static, ShellUi>, c: CommandKind) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(c);
    st.drain_actions();
    // The command may bump the document version, which would rebuild the real
    // timeline: keep the script of the test.
    st.sim_script_cache = Some((st.doc_version, std::sync::Arc::new(two_ops())));
}

/// The card on a script of our own at the playhead `t`; op 0 is the seeded
/// Contour1, op 1 does not exist in the document.
fn card_with(sc: Script, t: f64) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::seeded();
    sh.state.sim = Some(Sim { t, playing: false, speed: 4.0 });
    sh.state.sim_script_cache = Some((sh.state.doc_version, std::sync::Arc::new(sc)));
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 140.0)).build_ui_state(
        move |ui, sh: &mut ShellUi| {
            let card = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(1400.0, 90.0));
            let sc = crate::egui_app::shell::cached_script(&mut sh.state);
            let _ = playback_card::draw(ui, &mut sh.state, card, &sc);
        },
        sh,
    );
    h.run_steps(3);
    h
}

fn two_ops() -> Script {
    let seg = |op: usize, z0: f64, z1: f64, feed: Option<f64>| camcraft_app::sim::Seg {
        from: Point3::new(0.0, 0.0, z0),
        to: Point3::new(0.0, 0.0, z1),
        arc: None,
        secs: 1.0,
        dwell: 0.0,
        feed,
        op,
        abc: ([0.0; 3], [0.0; 3]),
        pl: 1.0,
        rl: 0.0,
        rot: None,
        work: None,
    };
    // Op 0 (Contour1): a rapid, then a cut to -5. Op 1: not in the document.
    // Op 2 (Contour1 again, so a real op at index 2): a cut to -13.
    let mut sc = Script { ops: vec!["Contour1".into(), "Ghost".into(), "Contour1".into()], ..Default::default() };
    sc.segs = vec![
        seg(0, 20.0, 5.0, None),
        seg(0, 5.0, -5.0, Some(300.0)),
        seg(1, 9.0, -9.0, Some(300.0)),
        seg(2, 7.0, -13.0, Some(300.0)),
    ];
    sc.cum = vec![1.0, 2.0, 3.0, 4.0];
    sc.total = 4.0;
    sc
}

fn has(h: &Harness<'static, ShellUi>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

#[test]
fn a_work_offset_moved_without_an_edit_moves_the_readout_and_the_op_keeps_its_own_depth() {
    let mut h = card_with(two_ops(), 1.5);
    let docs = h.state().state.doc_version;
    origin_z(&mut h, 2.0);
    h.run_steps(3);
    assert_eq!(h.state().state.doc_version, docs, "the offset moved with no document edit");
    // Op 0 at 1.5 s is at world Z 0; its own deepest cut is world Z -5 (op 1's -9 is not its).
    let want = format!("Tip Z {} mm \u{b7} WCS G54 \u{b7} Deepest cut Z {} mm \u{b7} {FIXTURE}", mm(0.0 - 2.0), mm(-5.0 - 2.0));
    assert!(has(&h, &want), "world Z less the origin z of 2: {want}");
    origin_z(&mut h, 20.0);
    h.run_steps(3);
    let want = format!("Tip Z {} mm \u{b7} WCS G54 \u{b7} Deepest cut Z {} mm \u{b7} {FIXTURE}", mm(0.0 - 20.0), mm(-5.0 - 20.0));
    assert!(has(&h, &want), "the readout follows the offset at once: {want}");
}

#[test]
fn a_rapid_is_named_and_a_later_operation_keeps_its_own_depth() {
    let mut h = card_with(two_ops(), 0.5);
    origin_z(&mut h, 2.0);
    h.run_steps(3);
    // Half way down the opening rapid: world Z 12.5. The rapid is not a cut.
    let want = format!("Tip Z {} mm (rapid) \u{b7} WCS G54 \u{b7} Deepest cut Z {} mm \u{b7} {FIXTURE}", mm(12.5 - 2.0), mm(-5.0 - 2.0));
    assert!(has(&h, &want), "{want}");
    // Op 2 is the third operation: its own world depth -13 (op 0's is -5).
    let mut h = card_with(two_ops(), 3.5);
    origin_z(&mut h, 2.0);
    h.run_steps(3);
    let want = format!("Tip Z {} mm \u{b7} WCS G54 \u{b7} Deepest cut Z {} mm \u{b7} {FIXTURE}", mm(-3.0 - 2.0), mm(-13.0 - 2.0));
    assert!(has(&h, &want), "{want}");
}

#[test]
fn before_any_operation_the_tip_has_no_work_offset_beside_it() {
    let mut h = card_with(two_ops(), 0.0);
    origin_z(&mut h, 2.0);
    let st = &mut h.state_mut().state;
    let mut cache = crate::sim_readout::ReadoutCache::default();
    let empty = std::sync::Arc::new(Script::default());
    let text = crate::sim_readout::line(&mut cache, &st.world, &empty, 0.0, Unit::Millimeters, None);
    assert_eq!(text, format!("Tip Z {} mm", mm(0.0 - 2.0)), "the active setup's origin, and no WCS or depth of an operation");
}

#[test]
fn an_operation_the_document_does_not_have_is_not_posted_never_a_world_number() {
    let h = card_with(two_ops(), 2.5);
    assert!(has(&h, &format!("Tip Z not posted (flipped Z or tilted WCS) \u{b7} Deepest cut Z not posted \u{b7} {FIXTURE}")));
}

#[test]
fn a_flipped_z_is_not_posted_and_a_flipped_x_leaves_the_numbers() {
    let mut h = card_with(two_ops(), 1.5);
    origin_z(&mut h, 2.0);
    run_cmd(&mut h, CommandKind::SetWcsFlip { flip: [true, false, false] });
    h.run_steps(3);
    let want = format!("Tip Z {} mm \u{b7} WCS G54 \u{b7} Deepest cut Z {} mm \u{b7} {FIXTURE}", mm(-2.0), mm(-7.0));
    assert!(has(&h, &want), "a flipped X moves no Z: {want}");
    run_cmd(&mut h, CommandKind::SetWcsFlip { flip: [false, false, true] });
    h.run_steps(3);
    let want = format!("Tip Z not posted (flipped Z or tilted WCS) \u{b7} WCS G54 \u{b7} Deepest cut Z not posted \u{b7} {FIXTURE}");
    assert!(has(&h, &want), "a flipped Z is named, not guessed: {want}");
}

#[test]
fn a_still_frame_builds_nothing_and_each_changed_input_builds_its_own_part() {
    let mut h = card_with(two_ops(), 1.5);
    let built = h.state().state.sim_readout_cache.built;
    h.run_steps(5);
    assert_eq!(h.state().state.sim_readout_cache.built, built, "a still frame builds neither the depths nor the line");
    origin_z(&mut h, 3.0);
    h.run_steps(3);
    let after = h.state().state.sim_readout_cache.built;
    assert_eq!((after.0, after.1), (built.0, built.1 + 1), "a work offset change rebuilds the line only");
    h.state_mut().state.sim_script_cache = Some((h.state().state.doc_version, std::sync::Arc::new(two_ops())));
    h.run_steps(3);
    assert_eq!(h.state().state.sim_readout_cache.built.0, after.0 + 1, "a new script builds the depths again");
}

#[test]
fn the_fixture_word_is_the_checks_row_and_is_read_again_only_when_the_document_changes() {
    let mut h = card_with(two_ops(), 1.5);
    let st = &mut h.state_mut().state;
    let row = st.check_rows().into_iter().find(|r| r.check == Check::Fixture).map(|r| r.verdict);
    assert!(row.is_some(), "the Checks tab has a Fixture row");
    let computed = st.checks_cache.computed();
    for _ in 0..5 {
        assert_eq!(st.fixture_verdict(), row, "the word is the row's verdict");
    }
    assert_eq!(st.checks_cache.computed(), computed, "asking again computes nothing");
    st.doc_version += 1;
    assert_eq!(st.fixture_verdict(), row);
    assert_eq!(st.checks_cache.computed(), computed + 1, "an edited document reads the rows again, once");
}
