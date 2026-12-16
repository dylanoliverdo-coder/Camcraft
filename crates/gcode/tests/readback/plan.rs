//! Tests of the expected plan: each field is pinned by a value worked out by hand from the golden `.cl` text.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use camcraft_cl::cl::text::from_text;
use camcraft_cl::cl::{ArcPlane, CompSide, CompSpan, CycleKind, Move, MoveKind, Toolpath};
use camcraft_cl::geo2d::Point2;
use camcraft_cl::geometry::Point3;
use camcraft_gcode::readback::{plan_op, OpFacts, OpPlan, PlanError, PlanFrame, PlanKind};

const DRILL: &str = include_str!("../../../app/tests/golden/drill_plate.cl");
const POCKET: &str = include_str!("../../../app/tests/golden/pocket_zigzag_plate_with_island.cl");
const CONTOUR: &str = include_str!("../../../app/tests/golden/contour_plate_with_hole.cl");

fn path(text: &str) -> Toolpath {
    from_text(text).expect("golden parses")
}

fn facts(name: &str, tool: u32, clearance: f64, retract: f64) -> OpFacts<'_> {
    OpFacts { name, tool_number: tool, clearance_z: clearance, retract_z: retract, work_offset: None }
}

fn plan(text: &str, f: &OpFacts<'_>, frame: &PlanFrame) -> OpPlan {
    plan_op(&path(text), f, frame).expect("plans")
}

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn plan_of_the_drilling_golden_pins_tool_heights_holes_and_envelope() {
    let p = plan(DRILL, &facts("Drill1", 4, 5.0, 5.0), &PlanFrame::IDENTITY);
    assert_eq!((p.tool_number, p.clearance_z, p.retract_z), (4, 5.0, 5.0));
    assert_eq!(p.cycles.len(), 2);
    assert_eq!((p.cycles[0].kind, p.cycles[0].xy, p.cycles[0].r_z, p.cycles[0].bottom_z), (CycleKind::Drill, [10.0, 10.0], 0.0, -5.0));
    assert_eq!((p.cycles[1].kind, p.cycles[1].xy, p.cycles[1].r_z, p.cycles[1].bottom_z), (CycleKind::Drill, [30.0, 10.0], 0.0, -3.0));
    assert_eq!(p.pass_depths, vec![-3.0, -5.0]);
    assert_eq!((p.envelope.min, p.envelope.max), ([10.0, 10.0, -5.0], [30.0, 10.0, 5.0]));
    assert_eq!(p.moves.len(), 9);
    assert_eq!(p.moves[1].kind, PlanKind::HoleCut(0));
    assert_eq!(p.moves[6].kind, PlanKind::HoleCut(1));
    assert_eq!(p.moves[0].kind, PlanKind::Rapid);
}

#[test]
fn plan_of_the_pocket_golden_pins_pass_depths_and_envelope() {
    let p = plan(POCKET, &facts("Pocket1", 3, 5.0, 2.0), &PlanFrame::IDENTITY);
    assert_eq!(p.pass_depths, vec![-2.0, -4.0]);
    assert_eq!((p.envelope.min, p.envelope.max), ([0.0, 0.0, -4.0], [26.0, 26.0, 5.0]));
    assert_eq!(p.moves.len(), 264);
    assert_eq!(p.moves.iter().filter(|m| m.kind == PlanKind::Cut).count(), 210);
    assert_eq!(p.moves.iter().filter(|m| m.kind == PlanKind::Rapid).count(), 54);
}

#[test]
fn plan_of_the_contour_golden_pins_arcs_and_depths() {
    let p = plan(CONTOUR, &facts("Contour1", 2, 5.0, 5.0), &PlanFrame::IDENTITY);
    assert_eq!(p.pass_depths, vec![-2.0, -4.0]);
    // #7026: 18, the seam chord of each level is an arc on its corner circle.
    assert_eq!(p.moves.iter().filter(|m| m.arc.is_some()).count(), 18);
    assert_eq!((p.envelope.min[2], p.envelope.max[2]), (-4.0, 5.0));
    // The end points run X -3..43.514 and Y -6.306..23; an arc may pass them, so one-sided.
    assert!(p.envelope.min[0] <= -3.0 + 1e-6);
    assert!(p.envelope.min[1] <= -6.306);
    assert!(p.envelope.max[0] >= 43.514);
    assert!(p.envelope.max[1] >= 23.0);
}

#[test]
fn the_envelope_holds_the_quarter_point_of_an_arc() {
    // Half circle (10,0) -> (-10,0) about the origin, counter-clockwise: it passes (0,10).
    let m = Move::new(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(-10.0, 0.0, 0.0), Some(500.0)).with_arc(Point2::new(0.0, 0.0), true);
    let p = plan_op(&Toolpath::new(vec![m]), &facts("Arc", 1, 5.0, 5.0), &PlanFrame::IDENTITY).expect("plans");
    assert!(near(p.envelope.max[1], 10.0), "max y {}", p.envelope.max[1]);
    assert!(near(p.envelope.min[1], 0.0), "min y {}", p.envelope.min[1]);
    // The same half circle clockwise passes (0,-10).
    let m = Move::new(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(-10.0, 0.0, 0.0), Some(500.0)).with_arc(Point2::new(0.0, 0.0), false);
    let p = plan_op(&Toolpath::new(vec![m]), &facts("Arc", 1, 5.0, 5.0), &PlanFrame::IDENTITY).expect("plans");
    assert!(near(p.envelope.min[1], -10.0) && near(p.envelope.max[1], 0.0));
}

#[test]
fn plan_in_a_shifted_frame_moves_every_point_and_height() {
    let frame = PlanFrame { origin: [10.0, 20.0, 30.0], sign: [1.0; 3] };
    let p = plan(DRILL, &facts("Drill1", 4, 5.0, 5.0), &frame);
    assert_eq!(p.cycles[0].xy, [0.0, -10.0]);
    assert_eq!((p.cycles[0].bottom_z, p.cycles[0].r_z, p.clearance_z), (-35.0, -30.0, -25.0));
    assert_eq!(p.start, [0.0, -10.0, -25.0]);
}

#[test]
fn plan_with_a_reversed_x_flips_the_arc_sense() {
    let base = plan(CONTOUR, &facts("Contour1", 2, 5.0, 5.0), &PlanFrame::IDENTITY);
    let flipped = plan(CONTOUR, &facts("Contour1", 2, 5.0, 5.0), &PlanFrame { origin: [0.0; 3], sign: [-1.0, 1.0, 1.0] });
    for (a, b) in base.moves.iter().zip(&flipped.moves) {
        assert_eq!(b.to[0], -a.to[0] + 0.0);
        match (a.arc, b.arc) {
            (Some(x), Some(y)) => {
                assert_ne!(x.ccw, y.ccw);
                assert!(near(y.center.x, -x.center.x) && near(y.center.y, x.center.y));
            }
            (None, None) => {}
            _ => panic!("arc lost or gained"),
        }
    }
}

fn err(p: &Toolpath, f: &OpFacts<'_>, frame: &PlanFrame) -> PlanError {
    plan_op(p, f, frame).expect_err("must refuse")
}

fn line(from: Point3, to: Point3) -> Move {
    Move::new(MoveKind::Feed, from, to, Some(100.0))
}

#[test]
fn an_empty_toolpath_is_a_clean_error() {
    let e = err(&Toolpath::default(), &facts("Op", 1, 5.0, 5.0), &PlanFrame::IDENTITY);
    assert_eq!(e, PlanError::Empty { op: "Op".into() });
}

#[test]
fn a_non_finite_point_is_a_clean_error_with_its_move() {
    let mut p = path(POCKET);
    p.moves[3].to.x = f64::NAN;
    let e = err(&p, &facts("Op", 1, 5.0, 5.0), &PlanFrame::IDENTITY);
    assert_eq!(e, PlanError::NonFinite { op: "Op".into(), at: 3 });
}

#[test]
fn an_unchained_path_is_a_clean_error() {
    let mut p = path(DRILL);
    p.moves[2].from.x += 1.0;
    let e = err(&p, &facts("Op", 1, 5.0, 5.0), &PlanFrame::IDENTITY);
    assert_eq!(e, PlanError::Unchained { op: "Op".into(), at: 2 });
}

#[test]
fn a_frame_that_turns_z_over_is_refused() {
    let frame = PlanFrame { origin: [0.0; 3], sign: [1.0, 1.0, -1.0] };
    let e = err(&path(DRILL), &facts("Op", 1, 5.0, 5.0), &frame);
    assert_eq!(e, PlanError::FlippedToolAxis { op: "Op".into() });
}

#[test]
fn a_retract_above_clearance_and_an_offset_of_7_are_bad_facts() {
    let bad = PlanError::BadFacts { op: "Op".into() };
    assert_eq!(err(&path(DRILL), &facts("Op", 1, 5.0, 6.0), &PlanFrame::IDENTITY), bad);
    let mut f = facts("Op", 1, 5.0, 5.0);
    f.work_offset = Some(7);
    assert_eq!(err(&path(DRILL), &f, &PlanFrame::IDENTITY), bad);
    f.work_offset = Some(0);
    assert_eq!(err(&path(DRILL), &f, &PlanFrame::IDENTITY), bad);
    let frame = PlanFrame { origin: [0.0; 3], sign: [0.5, 1.0, 1.0] };
    assert_eq!(err(&path(DRILL), &facts("Op", 1, 5.0, 5.0), &frame), bad);
}

#[test]
fn a_tilted_move_and_a_compensated_span_are_named_unsupported() {
    let what = |e: PlanError| match e {
        PlanError::Unsupported { what, .. } => what,
        other => panic!("not unsupported: {other:?}"),
    };
    let a = p3(0.0, 0.0, 0.0);
    let b = p3(5.0, 0.0, 0.0);
    let tilted = Toolpath::new(vec![line(a, b).attach_axis(Some([1.0, 0.0, 0.0]))]);
    assert_eq!(what(err(&tilted, &facts("Op", 1, 5.0, 5.0), &PlanFrame::IDENTITY)), "a tilted or rotary move");
    let mut comp = Toolpath::new(vec![line(a, b)]);
    comp.comps.push(CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first: 0, last: 0, programmed: vec![line(a, b), line(a, b)] });
    assert_eq!(what(err(&comp, &facts("Op", 1, 5.0, 5.0), &PlanFrame::IDENTITY)), "control cutter compensation");
}

/// Run `f` on a worker; fail on a panic or when no answer comes in five seconds.
fn in_time<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(v) => {
            assert!(worker.join().is_ok(), "worker panicked");
            v
        }
        Err(_) => panic!("no answer in 5 s (hang or panic)"),
    }
}

#[test]
fn degenerate_inputs_do_not_panic_or_hang() {
    in_time(|| {
        let f = facts("Op", 1, 5.0, 5.0);
        let one = Toolpath::new(vec![line(p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 0.0))]);
        assert!(plan_op(&Toolpath::default(), &f, &PlanFrame::IDENTITY).is_err());
        assert!(plan_op(&one, &f, &PlanFrame::IDENTITY).is_ok());
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(plan_op(&one, &facts("Op", 1, bad, 5.0), &PlanFrame::IDENTITY).is_err());
            assert!(plan_op(&one, &facts("Op", 1, 5.0, bad), &PlanFrame::IDENTITY).is_err());
            assert!(plan_op(&one, &f, &PlanFrame { origin: [bad, 0.0, 0.0], sign: [1.0; 3] }).is_err());
        }
        let n = 200_000;
        let moves: Vec<Move> = (0..n).map(|i| line(p3(f64::from(i), 0.0, 0.0), p3(f64::from(i + 1), 0.0, 0.0))).collect();
        let p = plan_op(&Toolpath::new(moves), &f, &PlanFrame::IDENTITY).expect("plans");
        assert_eq!(p.moves.len(), n as usize);
        assert_eq!(p.envelope.max[0], f64::from(n));
    });
}

#[test]
fn a_ramp_is_no_pass_depth_and_the_level_cut_after_it_is() {
    // Two ramp segments (dz -1 each) then a level cut at Z-2: only -2 is a pass.
    let ramp = Toolpath::new(vec![
        line(p3(0.0, 0.0, 0.0), p3(10.0, 0.0, -1.0)),
        line(p3(10.0, 0.0, -1.0), p3(20.0, 0.0, -2.0)),
        line(p3(20.0, 0.0, -2.0), p3(30.0, 0.0, -2.0)),
    ]);
    let p = plan_op(&ramp, &facts("Ramp", 1, 5.0, 5.0), &PlanFrame::IDENTITY).expect("plans");
    assert_eq!(p.pass_depths, vec![-2.0]);
}

#[test]
fn a_full_circle_and_a_nearly_closed_arc_keep_the_whole_circle_in_the_envelope() {
    let circle = |to_y: f64| {
        let m = Move::new(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(10.0, to_y, 0.0), Some(500.0)).with_arc(Point2::new(0.0, 0.0), true);
        plan_op(&Toolpath::new(vec![m]), &facts("Circle", 1, 5.0, 5.0), &PlanFrame::IDENTITY).expect("plans")
    };
    for p in [circle(0.0), circle(5e-7)] {
        assert!(near(p.envelope.min[0], -10.0) && near(p.envelope.max[0], 10.0), "x {:?}", p.envelope);
        assert!(near(p.envelope.min[1], -10.0) && near(p.envelope.max[1], 10.0), "y {:?}", p.envelope);
    }
}

#[test]
fn a_cycle_that_does_not_fit_its_moves_is_named_unsupported() {
    let mut out_of_range = path(DRILL);
    out_of_range.cycles[0].first_move = 99;
    let mut out_of_order = path(DRILL);
    out_of_order.cycles[0].first_move = 6;
    out_of_order.cycles[1].first_move = 1;
    for p in [out_of_range, out_of_order] {
        let e = err(&p, &facts("Op", 1, 5.0, 5.0), &PlanFrame::IDENTITY);
        assert_eq!(e, PlanError::Unsupported { op: "Op".into(), what: "a cycle that does not fit its moves" });
    }
}

#[test]
fn a_frame_that_overflows_a_finite_input_is_refused_by_name() {
    let frame = PlanFrame { origin: [-1e308, 0.0, 0.0], sign: [1.0; 3] };
    let p = Toolpath::new(vec![line(p3(0.0, 0.0, 0.0), p3(1e308, 1.0, 0.0))]);
    let e = err(&p, &facts("Op", 1, 5.0, 5.0), &frame);
    assert_eq!(e, PlanError::NonFinite { op: "Op".into(), at: 0 });
    // A height that overflows is a bad fact.
    let frame = PlanFrame { origin: [0.0, 0.0, -1e308], sign: [1.0; 3] };
    let p = Toolpath::new(vec![line(p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 0.0))]);
    let e = err(&p, &facts("Op", 1, 1e308, 1e308), &frame);
    assert_eq!(e, PlanError::BadFacts { op: "Op".into() });
}

#[test]
fn two_cycles_on_one_first_move_are_refused_not_merged() {
    let mut p = path(DRILL);
    p.cycles[1].first_move = p.cycles[0].first_move;
    let e = err(&p, &facts("Op", 1, 5.0, 5.0), &PlanFrame::IDENTITY);
    assert_eq!(e, PlanError::Unsupported { op: "Op".into(), what: "a cycle that does not fit its moves" });
}

#[test]
fn a_vertical_arc_with_equal_end_z_is_no_level_pass() {
    let arc = |plane| {
        let m = Move::new(MoveKind::Feed, p3(0.0, 0.0, 0.0), p3(10.0, 0.0, 0.0), Some(500.0)).with_arc_in(Point2::new(5.0, 0.0), true, plane);
        plan_op(&Toolpath::new(vec![m]), &facts("Arc", 1, 5.0, 5.0), &PlanFrame::IDENTITY).expect("plans")
    };
    assert!(arc(ArcPlane::Xz).pass_depths.is_empty(), "an Xz arc is not a level pass");
    assert_eq!(arc(ArcPlane::Xy).pass_depths, vec![0.0], "the flat arc still is");
}
