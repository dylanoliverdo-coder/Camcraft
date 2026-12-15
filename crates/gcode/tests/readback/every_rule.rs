//! The clean programs pass every rule when every input is stated: stock, a stroke, and for LinuxCNC a path tolerance.

use camcraft_gcode::readback::RuleId;

use super::two_ops::{hole, slot, two_ops};
use super::{assert_all_pass, fanuc_contour_inch, fanuc_drill, fanuc_pocket, linuxcnc_contour, WIDE};

#[test]
fn the_clean_fanuc_pocket_passes_every_rule() {
    let r = fanuc_pocket().with_travel(WIDE).run();
    assert_all_pass(&r);
    assert!(r.status(RuleId::PathTolerance).is_none(), "the rule the input leaves out");
}

#[test]
fn the_clean_fanuc_drilling_passes_every_rule() {
    assert_all_pass(&fanuc_drill().with_travel(WIDE).run());
}

#[test]
fn the_clean_linuxcnc_contour_passes_every_rule() {
    let r = linuxcnc_contour().with_travel(WIDE).with_tolerance(Some(0.05), true).run();
    assert_all_pass(&r);
    assert_eq!(r.checks.len(), RuleId::ALL.len(), "every rule is judged");
}

#[test]
fn the_clean_inch_fanuc_contour_passes_every_rule() {
    assert_all_pass(&fanuc_contour_inch().with_travel(WIDE).run());
}

#[test]
fn the_clean_two_operation_program_passes_every_rule() {
    assert_all_pass(&two_ops(vec![slot(), hole()]).with_travel(WIDE).run());
}
