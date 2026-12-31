//! Tests of rule `coverage`: every planned cut and hole is in the program.

use camcraft_gcode::readback::{RuleId, Status};

use super::{drop_line, fanuc_drill, fanuc_pocket, has, status};

#[test]
fn every_planned_cut_is_covered() {
    let r = fanuc_pocket().run();
    assert_eq!(status(&r, RuleId::Coverage), Status::Pass);
    assert_eq!(status(&fanuc_drill().run(), RuleId::Coverage), Status::Pass);
}

#[test]
fn a_dropped_cutting_line_fails_coverage_after_the_line_before() {
    let case = fanuc_pocket();
    let r = case.with_text(drop_line(&case.text, 15)).run();
    assert!(has(&r, RuleId::Coverage, 14), "{:#?}", r.findings);
    let f = r.findings.iter().find(|f| f.rule == RuleId::Coverage).expect("finding");
    assert!(f.message.contains("after line 14") && f.message.contains("X4.010 Y4.010 Z-2.000"), "{}", f.message);
    assert!(r.blocks_post());
}

#[test]
fn a_dropped_hole_fails_coverage() {
    // Line 21 is the second G81 (X30 Y10 to Z-3); the first G81 is line 15.
    let case = fanuc_drill();
    let r = case.with_text(drop_line(&case.text, 21)).run();
    assert!(has(&r, RuleId::Coverage, 15), "{:#?}", r.findings);
    assert!(r.findings.iter().any(|f| f.message.contains("X30.000 Y10.000")));
}
