//! Tests of rule `clearance`: travel that the post wrote itself (off the planned rapids) stays above the
//! clearance height when it leads into an operation, and above the retract height inside one.
//! Lines: pocket 12 `G00 X4.51 Y4.61 Z5.`, 19 `G00 X22.665 Y7.01 Z5.`, 20 `G00 X7.334 Y7.01 Z5.`;
//! drilling 9 `G00 G43 H04 Z5.`, 12 `G00 X10. Y10.` (the post's own approach, not in the CL; #6320);
//! two operations 14 `G00 Z5.`, 18 `G00 X30. Y5.`.

use camcraft_gcode::readback::{RuleId, Status, Unit};
use camcraft_gcode::Dialect;

use super::two_ops::{hole, slot, two_ops};
use super::{assert_clean, fanuc_drill, fanuc_pocket, golden_plan_at, has, mutate, status, Case};

const POCKET_CL: &str = include_str!("../../../app/tests/golden/pocket_zigzag_plate_with_island.cl");
const POCKET_NC: &str = include_str!("../../../app/tests/golden/nc/pocket_zigzag_plate_with_island.nc");

/// The pocket with clearance 5 and retract 2.
fn pocket_retract_2() -> Case {
    Case::new(POCKET_NC, Dialect::fanuc(), Unit::Millimeters, vec![golden_plan_at(POCKET_CL, "Pocket1", 3, 5.0, 2.0)])
}

#[test]
fn the_posts_own_approach_at_clearance_passes() {
    let case = fanuc_drill();
    assert_eq!(status(&case.run(), RuleId::Clearance), Status::Pass);
    // The same approach one millimetre lower is judged, and fails.
    // #6320: the approach height rides the G43 block (line 9); the X/Y traverse after it is judged.
    let r = case.with_text(mutate(&case.text, 9, "Z5.", "Z4.")).run();
    assert!(has(&r, RuleId::Clearance, 12), "{:#?}", r.findings);
}

#[test]
fn an_approach_below_clearance_fails_clearance() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 12, "Z5.", "Z1.")).run();
    assert!(has(&r, RuleId::Clearance, 12), "{:#?}", r.findings);
    let f = r.findings.iter().find(|f| f.rule == RuleId::Clearance).expect("finding");
    assert!(f.message.contains("Z1.000") && f.message.contains("clearance height Z5.000"), "{}", f.message);
}

#[test]
fn travel_inside_an_operation_at_retract_height_passes() {
    let case = pocket_retract_2();
    let text = mutate(&mutate(&case.text, 19, "Z5.", "Z2."), 20, "Z5.", "Z2.");
    assert_clean(&case.with_text(text).run());
}

#[test]
fn travel_inside_an_operation_below_retract_fails() {
    let case = pocket_retract_2();
    let text = mutate(&mutate(&mutate(&case.text, 19, "Z5.", "Z1."), 20, "Z5.", "Z1."), 21, "Z2.", "Z1.");
    let r = case.with_text(text).run();
    assert!(has(&r, RuleId::Clearance, 20), "{:#?}", r.findings);
    let f = r.findings.iter().find(|f| f.rule == RuleId::Clearance).expect("finding");
    assert!(f.message.contains("retract height Z2.000"), "{}", f.message);
    assert_eq!(r.findings.iter().filter(|f| f.rule == RuleId::Clearance).count(), 1, "{:#?}", r.findings);
}

#[test]
fn an_approach_at_retract_height_between_two_operations_fails() {
    let mut first = slot();
    first.retract_z = 2.0;
    let case = two_ops(vec![first, hole()]);
    let r = case.with_text(mutate(&case.text, 14, "Z5.", "Z2.")).run();
    assert!(has(&r, RuleId::Clearance, 18), "{:#?}", r.findings);
    assert_eq!(status(&r, RuleId::Clearance), Status::Fail);
}
