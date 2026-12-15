//! Tests of rule `rapid-in-stock`. Stock is the box (-5, -5, -10)..(45, 30, 0) and the tool radius 3 mm.
//! Lines: pocket 14 `G01 X4.51 Y4.61 Z-2. F80.`; drilling 21 the second `G81` (R0., bottom Z-3.);
//! two operations 11 `G01 Z-1. F100.`, 20 `G81 X30. Y5. Z-6. R1. F80.`.

use camcraft_cl::cl::CycleKind;
use camcraft_gcode::readback::{Envelope, OpPlan, PlanCycle, PlanKind, RuleId, Status, Unit};
use camcraft_gcode::Dialect;

use super::two_ops::{hole, mv, slot, two_ops};
use super::{assert_clean, drop_line, fanuc_drill, fanuc_pocket, has, mutate, status, Case};

/// A slot at Z-2, a low link at Z-1 inside the cut slot (two planned rapids), and a second slot.
const LOW_LINK: &str = "%
O0005 (LOW LINK)
G21
G90 G17 G94 G54 G40 G49 G80
T01 M6
G43 H01
S8000 M3
G00 Z5.
G00 X0. Y0.
G00 Z1.
G01 Z-2. F100.
G01 X10. F300.
G00 Z-1.
G00 X0.
G01 Z-2. F100.
G01 Y5. F300.
G00 Z5.
M30
%
";

pub fn low_link() -> Case {
    let plan = OpPlan {
        name: "Link".to_string(),
        tool_number: 1,
        work_offset: Some(1),
        clearance_z: 5.0,
        retract_z: 5.0,
        pass_depths: vec![-2.0],
        cycles: Vec::new(),
        envelope: Envelope { min: [0.0, 0.0, -2.0], max: [10.0, 5.0, 5.0] },
        start: [0.0, 0.0, 5.0],
        moves: vec![
            mv([0.0, 0.0, 1.0], PlanKind::Rapid),
            mv([0.0, 0.0, -2.0], PlanKind::Cut),
            mv([10.0, 0.0, -2.0], PlanKind::Cut),
            mv([10.0, 0.0, -1.0], PlanKind::Rapid),
            mv([0.0, 0.0, -1.0], PlanKind::Rapid),
            mv([0.0, 0.0, -2.0], PlanKind::Cut),
            mv([0.0, 5.0, -2.0], PlanKind::Cut),
            mv([0.0, 5.0, 5.0], PlanKind::Rapid),
        ],
    };
    Case::new(LOW_LINK, Dialect::fanuc(), Unit::Millimeters, vec![plan])
}

/// Pecks in one hole at (10, 10) down to Z-6, written as plain moves. Each rapid down stays above the
/// depth cut so far: line 13 to Z-1.5 after a cut to Z-2, line 16 to Z-3.5 after a cut to Z-4.
const PECKS: &str = "%
O0007 (PECKS)
G21
G90 G17 G94 G54 G40 G49 G80
T01 M6
G43 H01
S2000 M3
G00 Z5.
G00 X10. Y10.
G00 Z1.
G01 Z-2. F100.
G00 Z1.
G00 Z-1.5
G01 Z-4. F100.
G00 Z1.
G00 Z-3.5
G01 Z-6. F100.
G00 Z5.
M30
%
";

fn pecks() -> Case {
    let plan = OpPlan {
        name: "Peck".to_string(),
        tool_number: 1,
        work_offset: Some(1),
        clearance_z: 5.0,
        retract_z: 5.0,
        pass_depths: vec![-6.0],
        cycles: vec![PlanCycle { kind: CycleKind::Deep, xy: [10.0, 10.0], r_z: 1.0, bottom_z: -6.0 }],
        envelope: Envelope { min: [10.0, 10.0, -6.0], max: [10.0, 10.0, 5.0] },
        start: [10.0, 10.0, 5.0],
        moves: vec![
            mv([10.0, 10.0, 1.0], PlanKind::Rapid),
            mv([10.0, 10.0, -6.0], PlanKind::HoleCut(0)),
            mv([10.0, 10.0, 5.0], PlanKind::Rapid),
        ],
    };
    Case::new(PECKS, Dialect::fanuc(), Unit::Millimeters, vec![plan])
}

#[test]
fn planned_rapids_under_the_stock_top_pass() {
    assert_clean(&low_link().run());
}

#[test]
fn a_diagonal_that_joins_two_planned_legs_fails() {
    let case = low_link();
    let text = mutate(&drop_line(&case.text, 14), 13, "G00 Z-1.", "G00 X0. Z-1.");
    let r = case.with_text(text).run();
    assert!(has(&r, RuleId::RapidInStock, 13), "{r:#?}");
    assert_eq!(status(&r, RuleId::RapidInStock), Status::Fail);
}

#[test]
fn a_planned_leg_run_backwards_is_off_the_plan() {
    // Line 13 rapids up the planned leg; a rapid back down that leg is not the planned motion.
    let case = low_link();
    let r = case.with_text(super::insert_line(&case.text, 14, "G00 Z-2.")).run();
    assert!(has(&r, RuleId::RapidInStock, 14), "{:#?}", r.findings);
}

#[test]
fn a_plunge_written_as_a_rapid_fails_rapid_in_stock() {
    let case = fanuc_pocket();
    let text = mutate(&mutate(&case.text, 14, "G01", "G00"), 14, " F80.", "");
    let r = case.with_text(text).run();
    assert!(has(&r, RuleId::RapidInStock, 14), "{:#?}", r.findings);
    assert!(r.blocks_post());
}

#[test]
fn rapids_in_a_hole_column_above_the_cut_depth_pass() {
    assert_clean(&pecks().run());
}

#[test]
fn a_rapid_below_the_drilled_depth_fails() {
    let case = pecks();
    let r = case.with_text(mutate(&case.text, 16, "Z-3.5", "Z-5.")).run();
    assert!(has(&r, RuleId::RapidInStock, 16), "{:#?}", r.findings);
    let f = r.findings.iter().find(|f| f.rule == RuleId::RapidInStock).expect("finding");
    assert!(f.message.contains("Z-5.000") && f.message.contains("Z-4.000"), "{}", f.message);
}

#[test]
fn a_cycle_r_plane_lowered_into_the_stock_fails() {
    // The second hole: the R plane at Z-2.9 is reached by a rapid before any cut in that hole.
    let case = fanuc_drill();
    let r = case.with_text(mutate(&case.text, 21, "R0.", "R-2.9")).run();
    assert!(has(&r, RuleId::RapidInStock, 21), "{:#?}", r.findings);
    assert!(r.blocks_post());
}

#[test]
fn no_stock_is_not_checked() {
    let mut case = fanuc_pocket();
    case.ops[0].stock = None;
    let r = case.run();
    assert_eq!(status(&r, RuleId::RapidInStock), Status::NotChecked("the setup states no stock".to_string()));
    assert!(r.findings.is_empty());
}

#[test]
fn each_operation_is_judged_with_its_own_stock() {
    let mut case = two_ops(vec![slot(), hole()]);
    case.ops[0].stock = None;
    // A plunge of the first operation written as a rapid: that operation states no stock.
    let first = case.with_text(mutate(&case.text, 11, "G01 Z-1. F100.", "G00 Z-1."));
    let r = first.run();
    assert!(!r.findings.iter().any(|f| f.rule == RuleId::RapidInStock), "{:#?}", r.findings);
    assert!(matches!(status(&r, RuleId::RapidInStock), Status::NotChecked(_)));
    // The second operation has stock: its R plane lowered into the stock fails.
    let mut second = case.with_text(mutate(&case.text, 20, "R1.", "R-2."));
    second.ops[0].stock = Some(super::STOCK);
    let r = second.run();
    assert!(has(&r, RuleId::RapidInStock, 20), "{:#?}", r.findings);
    second.ops[1].stock = None;
    let r = second.run();
    assert!(!r.findings.iter().any(|f| f.rule == RuleId::RapidInStock), "{:#?}", r.findings);
}
