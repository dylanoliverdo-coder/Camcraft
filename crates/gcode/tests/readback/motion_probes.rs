//! The probes of the #5813 pre-review, pinned: rapids into undrilled holes and R planes, a straight
//! rapid that stands for a planned climb, machine-frame XY rapids at depth, a reference start
//! (`G53 G0 Z0.`) over a stock above work Z0, and a bigger tool's rapid into an earlier tool's hole.
//! Lines: drilling 13 / 19 the rapids to Z0. over each hole, 15 / 21 the `G81` blocks (R0.);
//! pocket 18 `G01 X22.665 Y7.01 Z-2.`, the last cut before the first retract.

use camcraft_gcode::readback::{Envelope, OpPlan, PlanKind, RuleId, StockBox, Unit};
use camcraft_gcode::Dialect;

use super::golden_sweep::golden_case;
use super::two_ops::mv;
use super::{assert_clean, drop_line, fanuc_drill, fanuc_pocket, golden_plan, has, insert_line, mutate, status, Case};

const DRILL_CL: &str = include_str!("../../../app/tests/golden/drill_plate.cl");
const DRILL_NC: &str = include_str!("../../../app/tests/golden/nc/drill_plate.nc");
const TRACE_CL: &str = include_str!("../../../app/tests/golden/trace_plate_with_hole.cl");
const HAAS_TRACE_NC: &str = include_str!("../../../app/tests/golden/nc/haas/trace_plate_with_hole.nc");
const POCKET_CL: &str = include_str!("../../../app/tests/golden/pocket_zigzag_plate_with_island.cl");
const HAAS_POCKET_NC: &str = include_str!("../../../app/tests/golden/nc/haas/pocket_zigzag_plate_with_island.nc");

fn ris_lines(r: &camcraft_gcode::readback::Report) -> Vec<usize> {
    r.findings.iter().filter(|f| f.rule == RuleId::RapidInStock).map(|f| f.line).collect()
}

#[test]
fn a_rapid_into_an_undrilled_hole_is_off_the_plan() {
    let d = fanuc_drill();
    let r = d.with_text(mutate(&d.text, 19, "Z0.", "Z-2.9")).run();
    assert!(has(&r, RuleId::RapidInStock, 19), "{:#?}", r.findings);
    let r = d.with_text(mutate(&mutate(&d.text, 19, "Z0.", "Z-2.9"), 21, "R0.", "R-2.9")).run();
    assert!(has(&r, RuleId::RapidInStock, 19), "{:#?}", r.findings);
    let r = d.with_text(mutate(&mutate(&d.text, 13, "Z0.", "Z-2."), 15, "R0.", "R-2.")).run();
    assert!(has(&r, RuleId::RapidInStock, 13), "{:#?}", r.findings);
}

#[test]
fn an_r_plane_lowered_past_the_tolerance_fails() {
    let d = fanuc_drill();
    let r = d.with_text(mutate(&d.text, 21, "R0.", "R-0.02")).run();
    assert!(has(&r, RuleId::RapidInStock, 21), "{:#?}", r.findings);
    // Inside the tolerance (0.010 mm) it is the planned R plane.
    assert_clean(&d.with_text(mutate(&d.text, 21, "R0.", "R-0.005")).run());
}

#[test]
fn one_bad_rapid_gives_one_finding_not_a_cascade() {
    let c = fanuc_pocket();
    let r = c.with_text(mutate(&c.text, 21, "Z2.", "Z-1.")).run();
    assert_eq!(ris_lines(&r), vec![21], "{:#?}", r.findings);
}

/// Four planned rapids with no cut between: up, across at clearance, down into the cut channel, along it.
const CHAIN: &str = "%
O0010 (CHAIN)
G21
G90 G17 G94 G54 G40 G49 G80
T01 M6
G43 H01
S8000 M3
G00 Z5.
G00 X0. Y0.
G00 Z1.
G01 Z-1. F100.
G00 Z5.
G00 X20.
G00 Z-1.
G00 X40.
G01 Y5. F300.
G00 Z5.
M30
%
";

fn chain() -> Case {
    let plan = OpPlan {
        name: "Chain".to_string(),
        tool_number: 1,
        work_offset: Some(1),
        clearance_z: 5.0,
        retract_z: 5.0,
        pass_depths: vec![-1.0],
        cycles: Vec::new(),
        envelope: Envelope { min: [0.0, 0.0, -1.0], max: [40.0, 5.0, 5.0] },
        start: [0.0, 0.0, 5.0],
        moves: vec![
            mv([0.0, 0.0, 1.0], PlanKind::Rapid),
            mv([0.0, 0.0, -1.0], PlanKind::Cut),
            mv([0.0, 0.0, 5.0], PlanKind::Rapid),
            mv([20.0, 0.0, 5.0], PlanKind::Rapid),
            mv([20.0, 0.0, -1.0], PlanKind::Rapid),
            mv([40.0, 0.0, -1.0], PlanKind::Rapid),
            mv([40.0, 5.0, -1.0], PlanKind::Cut),
            mv([40.0, 5.0, 5.0], PlanKind::Rapid),
        ],
    };
    Case::new(CHAIN, Dialect::fanuc(), Unit::Millimeters, vec![plan])
}

#[test]
fn one_straight_rapid_does_not_stand_for_a_planned_climb() {
    let c = chain();
    assert_clean(&c.run());
    let t = insert_line(&drop_line(&drop_line(&drop_line(&c.text, 14), 13), 12), 12, "G00 X40. Z-1.");
    let r = c.with_text(t).run();
    assert!(has(&r, RuleId::RapidInStock, 12), "{:#?}", r.findings);
}

#[test]
fn a_machine_frame_xy_rapid_at_depth_is_judged() {
    let c = fanuc_pocket();
    let g28 = insert_line(&insert_line(&c.text, 19, "G91 G28 X0. Y0."), 20, "G90");
    let r = c.with_text(g28).run();
    assert!(has(&r, RuleId::RapidInStock, 19), "{:#?}", r.findings);
    let g53 = insert_line(&c.text, 19, "G53 G00 X0. Y0.");
    let r = c.with_text(g53).run();
    assert!(has(&r, RuleId::RapidInStock, 19), "{:#?}", r.findings);
    assert!(has(&r, RuleId::Clearance, 19), "{:#?}", r.findings);
}

#[test]
fn rapids_at_an_unwritten_reference_height_are_not_judged() {
    // After `G53 G00 Z0.` the tool is at the machine's reference height until a line writes Z.
    let c = fanuc_pocket();
    let t = insert_line(&insert_line(&insert_line(&c.text, 19, "G53 G00 Z0."), 20, "G00 X7.334 Y7.01"), 21, "G00 X15. Y15.");
    let r = c.with_text(t).run();
    assert!(!r.findings.iter().any(|f| matches!(f.rule, RuleId::RapidInStock | RuleId::Clearance)), "{:#?}", r.findings);
}

#[test]
fn a_reference_start_over_a_stock_above_work_zero_passes() {
    // `G53 G0 Z0.`, `G0 X Y`, `G0 X Y Z5.`: the third move starts at an unknown Z and is judged at its end.
    let c = fanuc_pocket();
    // #6320: the G43 block states Z; without it, the reference move is the first Z.
    let t = insert_line(&mutate(&c.text, 9, "G00 G43 H03 Z5.", "G43 H03"), 12, "G53 G00 Z0.");
    let t = insert_line(&mutate(&t, 13, "G00 X4.51 Y4.61 Z5.", "G00 X4.51 Y4.61"), 14, "G00 X4.51 Y4.61 Z5.");
    let mut h = c.with_text(t);
    h.ops[0].stock = Some(StockBox { min: [-5.0, -5.0, -10.0], max: [45.0, 30.0, 1.0] });
    let r = h.run();
    assert!(!r.findings.iter().any(|f| matches!(f.rule, RuleId::RapidInStock | RuleId::Clearance)), "{:#?}", r.findings);
    // The recorded Haas pocket at a stock top of 1.
    let (haas, _) = golden_case(HAAS_POCKET_NC, POCKET_CL, Dialect::haas(), Unit::Millimeters, 1.0).expect("plans");
    assert_eq!(ris_lines(&haas.run()), Vec::<usize>::new());
}

#[test]
fn the_haas_trace_golden_is_not_refused() {
    for top in [0.0, 1.0] {
        let (case, _) = golden_case(HAAS_TRACE_NC, TRACE_CL, Dialect::haas(), Unit::Millimeters, top).expect("plans");
        let r = case.run();
        assert_eq!(ris_lines(&r), Vec::<usize>::new(), "top {top}: {:#?}", r.findings);
    }
}

/// The drilling golden twice over the same holes: op 1 with T04 (radius 1.5), op 2 with T05 (radius 5).
fn spot_drill() -> Case {
    let lines: Vec<&str> = DRILL_NC.lines().collect();
    let mut t: Vec<String> = lines[..24].iter().map(|s| (*s).to_string()).collect();
    t.extend(["(OPERATION: Drill2 - DRILL - G54)", "T05 M6", "G43 H05", "S900 M3"].map(str::to_string));
    t.extend(lines[11..].iter().map(|s| (*s).to_string()));
    let mut c = Case::new(
        &(t.join("\n") + "\n"),
        Dialect::fanuc(),
        Unit::Millimeters,
        vec![golden_plan(DRILL_CL, "Drill1", 4), golden_plan(DRILL_CL, "Drill2", 5)],
    );
    c.ops[0].tool_radius = 1.5;
    c.ops[1].tool_radius = 5.0;
    c
}

#[test]
fn a_bigger_tool_may_not_rapid_into_an_earlier_tools_hole() {
    let c = spot_drill();
    assert_clean(&c.run());
    // Op 2, first hole: lines 31 `G00 X10. Y10. Z0.` and 33 `G81 X10. Y10. Z-5. R0. F60.`.
    assert_eq!(super::line_of(&c.text, 30), "G00 X10. Y10. Z0.");
    assert_eq!(super::line_of(&c.text, 32), "G81 X10. Y10. Z-5. R0. F60.");
    let r = c.with_text(mutate(&c.text, 32, "R0.", "R-4.")).run();
    assert!(has(&r, RuleId::RapidInStock, 32), "{:#?}", r.findings);
    let r = c.with_text(mutate(&mutate(&c.text, 30, "Z0.", "Z-4."), 32, "R0.", "R-4.")).run();
    assert!(has(&r, RuleId::RapidInStock, 30), "{:#?}", r.findings);
    assert_eq!(status(&r, RuleId::RapidInStock), camcraft_gcode::readback::Status::Fail);
}

/// A low link at Z-1 in a cut slot: rapid along X to 20, a short cut to 22, rapid on to 30.
const OVER_CUT: &str = "%
O0013 (OVER CUT)
G21
G90 G17 G94 G54 G40 G49 G80
T01 M6
G43 H01
S8000 M3
G00 Z5.
G00 X0. Y0.
G00 Z-1.
G00 X20.
G01 X22. F300.
G00 X30.
G00 Z5.
M30
%
";

fn over_cut() -> Case {
    let plan = OpPlan {
        name: "Link".to_string(),
        tool_number: 1,
        work_offset: Some(1),
        clearance_z: 5.0,
        retract_z: 5.0,
        pass_depths: vec![-1.0],
        cycles: Vec::new(),
        envelope: Envelope { min: [0.0, 0.0, -1.0], max: [30.0, 0.0, 5.0] },
        start: [0.0, 0.0, 5.0],
        moves: vec![
            mv([0.0, 0.0, -1.0], PlanKind::Rapid),
            mv([20.0, 0.0, -1.0], PlanKind::Rapid),
            mv([22.0, 0.0, -1.0], PlanKind::Cut),
            mv([30.0, 0.0, -1.0], PlanKind::Rapid),
            mv([30.0, 0.0, 5.0], PlanKind::Rapid),
        ],
    };
    Case::new(OVER_CUT, Dialect::fanuc(), Unit::Millimeters, vec![plan])
}

#[test]
fn a_rapid_over_a_planned_cut_is_off_the_plan() {
    // The planned rapids before and after the cut are in line with it; one rapid from 0 to 30 has
    // every corner on it, but it crosses the planned cut as a rapid: the runs keep it off the plan.
    let c = over_cut();
    assert_clean(&c.run());
    let t = insert_line(&drop_line(&drop_line(&drop_line(&c.text, 13), 12), 11), 11, "G00 X30.");
    let r = c.with_text(t).run();
    assert!(has(&r, RuleId::RapidInStock, 11), "{:#?}", r.findings);
}

fn motion_count(r: &camcraft_gcode::readback::Report, rule: RuleId, line: usize) -> usize {
    r.findings.iter().filter(|f| f.rule == rule && f.line == line).count()
}

#[test]
fn a_machine_frame_rapid_that_names_z_is_judged_at_its_start() {
    // From Z-2 inside the pocket (after line 18), every axis at once to the reference: through the wall.
    let c = fanuc_pocket();
    let g53 = c.with_text(insert_line(&c.text, 19, "G53 G00 X0. Y0. Z0.")).run();
    assert!(has(&g53, RuleId::RapidInStock, 19), "{:#?}", g53.findings);
    let g28 = c.with_text(insert_line(&insert_line(&c.text, 19, "G91 G28 X0. Y0. Z0."), 20, "G90")).run();
    assert!(has(&g28, RuleId::RapidInStock, 19), "{:#?}", g28.findings);
}

#[test]
fn a_g28_intermediate_point_is_an_ordinary_rapid() {
    // `G28 Z-5.` in G90 goes first to work Z-5, 3 mm below the cut, then home.
    let c = fanuc_pocket();
    let r = c.with_text(insert_line(&c.text, 19, "G28 Z-5.")).run();
    assert!(has(&r, RuleId::RapidInStock, 19), "{:#?}", r.findings);
    // An intermediate XY at depth across the island: one finding of each rule on the line.
    let r = c.with_text(insert_line(&c.text, 19, "G28 X7.334 Y7.01")).run();
    assert_eq!(motion_count(&r, RuleId::RapidInStock, 19), 1, "{:#?}", r.findings);
    assert_eq!(motion_count(&r, RuleId::Clearance, 19), 1, "{:#?}", r.findings);
}

#[test]
fn a_z_after_g53_below_zero_is_not_checked_not_assumed_at_reference() {
    let c = fanuc_pocket();
    let t = insert_line(&insert_line(&drop_line(&drop_line(&c.text, 20), 19), 19, "G53 G00 Z-1."), 20, "G00 X7.334 Y7.01");
    let r = c.with_text(t).run();
    assert!(!has(&r, RuleId::RapidInStock, 20) && !has(&r, RuleId::Clearance, 20), "{:#?}", r.findings);
    match status(&r, RuleId::RapidInStock) {
        // Named at the G53 line itself (the dive), before the XY rapid at the unknown height.
        camcraft_gcode::readback::Status::NotChecked(why) => assert!(why.contains("line 19") && why.contains("G53"), "{why}"),
        other => panic!("rapid-in-stock is {other:?}: {:#?}", r.findings),
    }
    // After `G53 G00 Z0.` the tool is at the reference height: the XY rapid is not judged, and passes.
    let t = insert_line(&insert_line(&c.text, 19, "G53 G00 Z0."), 20, "G00 X7.334 Y7.01");
    let r = c.with_text(t).run();
    assert_eq!(status(&r, RuleId::RapidInStock), camcraft_gcode::readback::Status::Pass, "{:#?}", r.findings);
    assert_eq!(status(&r, RuleId::Clearance), camcraft_gcode::readback::Status::Pass, "{:#?}", r.findings);
}

fn not_checked_at(r: &camcraft_gcode::readback::Report, rule: RuleId, line: usize) -> bool {
    matches!(r.status(rule), Some(camcraft_gcode::readback::Status::NotChecked(w)) if w.contains(&format!("line {line}:")))
}

#[test]
fn a_g90_g28_z0_dive_into_a_stock_above_work_zero_fails() {
    // From the retract height Z5 (after line 19), `G28 Z0.` in G90 goes first to work Z0, 1 mm into
    // a stock whose top is at Z1. With zero reference positions the reference is that same point.
    let c = fanuc_pocket();
    let mut h = c.with_text(insert_line(&c.text, 20, "G28 Z0."));
    h.ops[0].stock = Some(StockBox { min: [-5.0, -5.0, -10.0], max: [45.0, 30.0, 1.0] });
    let r = h.run();
    assert!(has(&r, RuleId::RapidInStock, 20), "{:#?}", r.findings);
    // The same with the G28 reference far above: two moves, the first one judged.
    let mut far = h.clone();
    far.options.references.g28 = Some(camcraft_geometry::geometry::Point3::new(0.0, 0.0, 500.0));
    assert!(has(&far.run(), RuleId::RapidInStock, 20));
    // `G91 G28 Z0.` goes straight up: not judged, no finding.
    let mut up = c.with_text(insert_line(&insert_line(&c.text, 20, "G91 G28 Z0."), 21, "G90"));
    up.ops[0].stock = Some(StockBox { min: [-5.0, -5.0, -10.0], max: [45.0, 30.0, 1.0] });
    let r = up.run();
    assert!(!r.findings.iter().any(|f| f.line == 21), "{:#?}", r.findings);
}

#[test]
fn a_g53_dive_below_zero_is_not_checked_whatever_follows() {
    let c = fanuc_pocket();
    // Alone, and the next line writes Z again.
    let r = c.with_text(insert_line(&c.text, 20, "G53 G00 Z-50.")).run();
    assert!(not_checked_at(&r, RuleId::RapidInStock, 20) && not_checked_at(&r, RuleId::Clearance, 20), "{r:#?}");
    // Followed by a machine-frame XY move.
    let t = insert_line(&insert_line(&insert_line(&c.text, 20, "G53 G00 Z-1."), 21, "G91 G28 X0. Y0."), 22, "G90");
    let r = c.with_text(t).run();
    assert!(not_checked_at(&r, RuleId::RapidInStock, 20), "{r:#?}");
}

#[test]
fn travel_before_the_first_z_is_not_checked() {
    // The pocket with no Z before two XY rapids at the program start.
    let c = fanuc_pocket();
    // #6320: the G43 block states the first Z; here it does not.
    let t = mutate(&c.text, 9, "G00 G43 H03 Z5.", "G43 H03");
    let t = mutate(&t, 12, "G00 X4.51 Y4.61 Z5.", "G00 X4.51 Y4.61");
    let t = insert_line(&insert_line(&t, 13, "G00 X20. Y20."), 14, "G00 X4.51 Y4.61 Z5.");
    let r = c.with_text(t).run();
    assert!(not_checked_at(&r, RuleId::RapidInStock, 12) && not_checked_at(&r, RuleId::Clearance, 12), "{r:#?}");
}
