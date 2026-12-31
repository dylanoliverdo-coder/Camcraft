//! #6372: the pure parts of the playback readout (depth per operation, the
//! text of each field). Every assertion reads the whole text or the whole
//! vector, so a value in the wrong place goes red. The world-backed
//! readout is tested in `egui_app/tests/playback_card/readout.rs`.
//! Provenance: our own tests over our own readout.

use camcraft_app::cl::{ArcMove, ArcPlane};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::sim::{Script, Seg};
use camcraft_app::units::Unit;

use crate::egui_app::issues_card::checks::Verdict;
use crate::egui_app::issues_card::fixture_cover::Cover;
use crate::sim_readout::{Deepest, Tail, deepest_by_op, fit_line, tail_text, tip_text};

fn seg(op: usize, from: [f64; 3], to: [f64; 3], feed: Option<f64>) -> Seg {
    Seg {
        from: Point3::new(from[0], from[1], from[2]),
        to: Point3::new(to[0], to[1], to[2]),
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
    }
}

fn script(ops: usize, segs: Vec<Seg>) -> Script {
    let mut sc = Script { ops: (0..ops).map(|i| format!("Op{i}")).collect(), ..Default::default() };
    sc.segs = segs;
    sc
}

#[test]
fn each_operation_keeps_its_own_lowest_fed_z_and_a_rapid_never_counts() {
    let sc = script(
        3,
        vec![
            seg(0, [0.0, 0.0, 5.0], [0.0, 0.0, -10.0], None),
            seg(0, [0.0, 0.0, 5.0], [0.0, 0.0, -3.0], Some(300.0)),
            seg(0, [0.0, 0.0, -3.0], [0.0, 0.0, -5.0], Some(300.0)),
            seg(1, [0.0, 0.0, 9.0], [0.0, 0.0, -1.0], Some(300.0)),
            seg(2, [0.0, 0.0, 0.0], [0.0, 0.0, -20.0], None),
        ],
    );
    assert_eq!(deepest_by_op(&sc), vec![Some(-5.0), Some(-1.0), None], "op 2 only rapids: no cut");
}

#[test]
fn a_move_of_another_operation_index_is_ignored_not_misfiled() {
    let sc = script(1, vec![seg(0, [0.0; 3], [0.0, 0.0, -2.0], Some(1.0)), seg(7, [0.0; 3], [0.0, 0.0, -9.0], Some(1.0))]);
    assert_eq!(deepest_by_op(&sc), vec![Some(-2.0)], "a seg that names no operation of the script is skipped");
}

#[test]
fn a_non_finite_point_is_skipped_and_never_the_depth() {
    let nan = f64::NAN;
    let all_nan = script(1, vec![seg(0, [0.0, 0.0, nan], [0.0, 0.0, nan], Some(1.0))]);
    assert_eq!(deepest_by_op(&all_nan), vec![None], "only non-finite points: no depth, not NaN");
    let low = script(1, vec![seg(0, [0.0, 0.0, f64::NEG_INFINITY], [0.0, 0.0, -4.0], Some(1.0))]);
    assert_eq!(deepest_by_op(&low), vec![Some(-4.0)], "-inf is not a depth");
    let from_nan = script(1, vec![seg(0, [0.0, 0.0, nan], [0.0, 0.0, -4.0], Some(1.0))]);
    assert_eq!(deepest_by_op(&from_nan), vec![Some(-4.0)]);
}

fn arc_seg(plane: ArcPlane, from: [f64; 3], to: [f64; 3], centre: [f64; 2], ccw: bool) -> Seg {
    let mut s = seg(0, from, to, Some(1.0));
    s.arc = Some(ArcMove { center: Point2::new(centre[0], centre[1]), ccw, plane });
    s
}

fn low_of(s: Seg) -> f64 {
    deepest_by_op(&script(1, vec![s]))[0].expect("a fed arc has a depth")
}

#[test]
fn a_helix_is_linear_in_z_so_its_endpoints_are_its_range() {
    let helix = arc_seg(ArcPlane::Xy, [10.0, 0.0, 2.0], [0.0, 10.0, -3.0], [0.0, 0.0], true);
    assert_eq!(low_of(helix), -3.0);
}

#[test]
fn a_vertical_arc_that_dips_below_both_ends_reports_its_interior_low() {
    // The reviewer's case: XZ arc (1,0,0) to (-1,0,0) about (X0, Z0), ccw,
    // reaches Z -1 at its midpoint; both ends are at Z 0.
    let xz = arc_seg(ArcPlane::Xz, [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0], true);
    assert!((low_of(xz) + 1.0).abs() < 1e-9, "XZ");
    // The same in YZ (clockwise from +Y to -Y goes through the bottom).
    let yz = arc_seg(ArcPlane::Yz, [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0], false);
    assert!((low_of(yz) + 1.0).abs() < 1e-9, "YZ");
    let over = arc_seg(ArcPlane::Xz, [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0], false);
    assert_eq!(low_of(over), 0.0, "an arc over the top has its ends as its low");
    // A dip between sample points: centre at Z 0.3, radius 2.5 about X 0; the bottom is at 77.5 % of the sweep.
    let odd = arc_seg(ArcPlane::Xz, [2.0, 0.0, 1.8], [-1.5, 0.0, -1.7], [0.0, 0.3], true);
    assert!((low_of(odd) - (0.3 - 2.5)).abs() < 1e-9, "the exact low, not the nearest sample");
}

#[test]
fn a_full_vertical_circle_reports_the_bottom_of_the_circle() {
    let circle = arc_seg(ArcPlane::Xz, [1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0], true);
    assert!((low_of(circle) + 1.0).abs() < 1e-9, "XZ circle");
    let yz = arc_seg(ArcPlane::Yz, [0.0, 0.0, 2.0], [0.0, 0.0, 2.0], [0.0, 5.0], false);
    assert!((low_of(yz) - 2.0).abs() < 1e-9, "YZ circle about (Y0, Z5) radius 3 reaches Z 2");
    // A zero-radius "circle" (ends on the centre) has no depth below its point.
    let point = arc_seg(ArcPlane::Xz, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0], true);
    assert_eq!(low_of(point), 0.0);
}

#[test]
fn the_tip_field_names_a_rapid_and_refuses_a_frame_it_cannot_state() {
    assert_eq!(tip_text(Some(-2.5), true, Unit::Millimeters), "Tip Z -2.500 mm (rapid)");
    assert_eq!(tip_text(Some(1.0), false, Unit::Millimeters), "Tip Z 1.000 mm");
    assert_eq!(tip_text(Some(-5.0), false, Unit::Inches), "Tip Z -0.19685 in");
    assert_eq!(tip_text(None, false, Unit::Millimeters), "Tip Z not posted (flipped Z or tilted WCS)");
}

#[test]
fn the_tail_states_each_field_in_order_and_leaves_out_what_it_does_not_know() {
    let cover = |checked, not_checked| Cover { checked, not_checked };
    let full = Tail { wcs: Some("G55".into()), deepest: Some(Deepest::Z(-15.0)), fixture: Some((Verdict::DidNotRun, cover(0, 2))), unit: Unit::Millimeters };
    assert_eq!(tail_text(&full), "WCS G55 \u{b7} Deepest cut Z -15.000 mm \u{b7} Fixture did not run (0 of 2 bodies checked)");
    let none = Tail { deepest: Some(Deepest::NoCut), fixture: Some((Verdict::Passed, cover(3, 0))), ..full.clone() };
    assert_eq!(tail_text(&none), "WCS G55 \u{b7} Deepest cut Z none \u{b7} Fixture passed (3 bodies checked)");
    let unposted = Tail { deepest: Some(Deepest::NotPosted), fixture: Some((Verdict::Failed, cover(1, 0))), ..full.clone() };
    assert_eq!(tail_text(&unposted), "WCS G55 \u{b7} Deepest cut Z not posted \u{b7} Fixture failed (1 body checked)");
    let empty = Tail { fixture: Some((Verdict::Passed, cover(0, 0))), ..unposted.clone() };
    assert!(tail_text(&empty).ends_with("Fixture passed (no bodies)"), "{}", tail_text(&empty));
    let bare = Tail { wcs: None, deepest: None, fixture: None, unit: Unit::Millimeters };
    assert_eq!(tail_text(&bare), "", "before the first move there is nothing to add");
    let inch = Tail { unit: Unit::Inches, ..full };
    assert!(inch.deepest == Some(Deepest::Z(-15.0)) && tail_text(&inch).contains("Deepest cut Z -0.59055 in"), "{}", tail_text(&inch));
}

/// The walk of 22 Dec: a narrow card drops the fixture's body count first,
/// then the work offset, so the fixture verdict itself is never cut.
#[test]
fn a_narrow_card_keeps_the_fixture_verdict_whole() {
    let full = "Tip Z 20.000 mm \u{b7} WCS preset 1 \u{b7} Deepest cut Z 20.000 mm \u{b7} Fixture did not run (0 of 1 body checked)";
    assert_eq!(fit_line(full, |_| true), full);
    let short = "Tip Z 20.000 mm \u{b7} WCS preset 1 \u{b7} Deepest cut Z 20.000 mm \u{b7} Fixture did not run";
    assert_eq!(fit_line(full, |l| l.len() <= short.len()), short);
    let shorter = "Tip Z 20.000 mm \u{b7} Deepest cut Z 20.000 mm \u{b7} Fixture did not run";
    assert_eq!(fit_line(full, |l| l.len() <= shorter.len()), shorter);
}
