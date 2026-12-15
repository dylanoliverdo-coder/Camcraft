//! Tests over two operations: a slot with tool 1, then one drilled hole with tool 2, hand-written program and plans.

use camcraft_cl::cl::CycleKind;
use camcraft_gcode::readback::{Envelope, OpPlan, PlanCycle, PlanKind, PlanMove, RuleId, Unit};
use camcraft_gcode::Dialect;

use super::{assert_clean, has, mutate, Case};

pub const TWO_OPS: &str = "%
O0002 (TWO OPS)
G21
G90 G17 G94 G54 G40 G49 G80
T01 M6
G43 H01
S8000 M3
G00 Z5.
G00 X0. Y0.
G00 Z1.
G01 Z-1. F100.
G01 X20. F300.
G01 Y10.
G00 Z5.
T02 M6
G43 H02
S2000 M3
G00 X30. Y5.
G00 Z1.
G81 X30. Y5. Z-6. R1. F80.
G80
G00 Z5.
M30
%
";

pub fn mv(to: [f64; 3], kind: PlanKind) -> PlanMove {
    PlanMove { to, arc: None, kind }
}

pub fn slot() -> OpPlan {
    OpPlan {
        name: "Slot".to_string(),
        tool_number: 1,
        work_offset: Some(1),
        clearance_z: 5.0,
        retract_z: 5.0,
        pass_depths: vec![-1.0],
        cycles: Vec::new(),
        envelope: Envelope { min: [0.0, 0.0, -1.0], max: [20.0, 10.0, 5.0] },
        start: [0.0, 0.0, 5.0],
        moves: vec![
            mv([0.0, 0.0, 1.0], PlanKind::Rapid),
            mv([0.0, 0.0, -1.0], PlanKind::Cut),
            mv([20.0, 0.0, -1.0], PlanKind::Cut),
            mv([20.0, 10.0, -1.0], PlanKind::Cut),
            mv([20.0, 10.0, 5.0], PlanKind::Rapid),
        ],
    }
}

pub fn hole() -> OpPlan {
    OpPlan {
        name: "Drill".to_string(),
        tool_number: 2,
        work_offset: Some(1),
        clearance_z: 5.0,
        retract_z: 5.0,
        pass_depths: vec![-6.0],
        cycles: vec![PlanCycle { kind: CycleKind::Drill, xy: [30.0, 5.0], r_z: 1.0, bottom_z: -6.0 }],
        envelope: Envelope { min: [30.0, 5.0, -6.0], max: [30.0, 5.0, 5.0] },
        start: [30.0, 5.0, 5.0],
        moves: vec![
            mv([30.0, 5.0, 1.0], PlanKind::Rapid),
            mv([30.0, 5.0, -6.0], PlanKind::HoleCut(0)),
            mv([30.0, 5.0, 1.0], PlanKind::Rapid),
        ],
    }
}

pub fn two_ops(plans: Vec<OpPlan>) -> Case {
    Case::new(TWO_OPS, Dialect::fanuc(), Unit::Millimeters, plans)
}

#[test]
fn the_clean_two_operation_program_passes() {
    assert_clean(&two_ops(vec![slot(), hole()]).run());
}

#[test]
fn the_second_operation_with_the_wrong_tool_fails_on_its_first_cut() {
    let case = two_ops(vec![slot(), hole()]);
    let r = case.with_text(mutate(&case.text, 15, "T02 M6", "T05 M6")).run();
    assert!(has(&r, RuleId::PlanMatch, 20), "{:#?}", r.findings);
    assert!(!has(&r, RuleId::PlanMatch, 11), "the first operation keeps its tool");
}

#[test]
fn two_operations_in_the_wrong_order_fail() {
    let r = two_ops(vec![hole(), slot()]).run();
    assert!(r.blocks_post(), "{:#?}", r.findings);
    assert!(has(&r, RuleId::PlanMatch, 20), "{:#?}", r.findings);
}
