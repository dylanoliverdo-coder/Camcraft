//! Tests of rule `path-tolerance` on the LinuxCNC golden: line 3 `G64 P0.025`, line 19 the first cut
//! `G1 X42.458 Y-4.861 Z-2 F100`, line 33 the plunge of the second contour.

use camcraft_gcode::readback::{RuleId, Status};

use super::{drop_line, has, insert_line, linuxcnc_contour, mutate, status, Case};

fn judged(required: f64) -> Case {
    linuxcnc_contour().with_tolerance(Some(required), true)
}

#[test]
fn a_tolerance_tight_enough_passes() {
    assert_eq!(status(&judged(0.05).run(), RuleId::PathTolerance), Status::Pass);
    assert_eq!(status(&judged(0.025).run(), RuleId::PathTolerance), Status::Pass, "equal is tight enough");
}

#[test]
fn exact_stop_passes() {
    let case = judged(0.01);
    let r = case.with_text(mutate(&case.text, 3, "G64 P0.025", "G61")).run();
    assert_eq!(status(&r, RuleId::PathTolerance), Status::Pass, "{:#?}", r.findings);
}

#[test]
fn no_tolerance_word_fails_on_the_first_cut() {
    let case = judged(0.05);
    let r = case.with_text(drop_line(&case.text, 3)).run();
    assert!(has(&r, RuleId::PathTolerance, 18), "line 19 moved up one: {:#?}", r.findings);
    assert_eq!(r.findings.iter().filter(|f| f.rule == RuleId::PathTolerance).count(), 1);
}

#[test]
fn a_bare_g64_fails_on_the_first_cut_under_it() {
    let case = judged(0.05);
    let r = case.with_text(mutate(&case.text, 3, "G64 P0.025", "G64")).run();
    assert!(has(&r, RuleId::PathTolerance, 19), "{:#?}", r.findings);
}

#[test]
fn a_tolerance_too_loose_fails_on_its_word() {
    let r = judged(0.01).run();
    assert!(has(&r, RuleId::PathTolerance, 3), "{:#?}", r.findings);
    let f = r.findings.iter().find(|f| f.rule == RuleId::PathTolerance).expect("finding");
    assert!(f.message.contains("0.0250") && f.message.contains("0.0100"), "{}", f.message);
    assert!(r.blocks_post());
}

#[test]
fn g64_p0_fails() {
    let case = judged(0.05);
    let r = case.with_text(mutate(&case.text, 3, "P0.025", "P0")).run();
    assert!(has(&r, RuleId::PathTolerance, 3), "{:#?}", r.findings);
}

#[test]
fn a_later_loose_word_fails_on_its_line() {
    let case = judged(0.05);
    let r = case.with_text(insert_line(&case.text, 33, "G64 P0.5")).run();
    assert!(has(&r, RuleId::PathTolerance, 33), "{:#?}", r.findings);
    assert!(!has(&r, RuleId::PathTolerance, 3));
}

#[test]
fn a_control_that_does_not_blend_is_not_checked() {
    let r = linuxcnc_contour().with_tolerance(Some(0.01), false).run();
    assert_eq!(
        status(&r, RuleId::PathTolerance),
        Status::NotChecked("the tolerance words of this control are not read".to_string())
    );
    assert!(r.findings.is_empty());
}

#[test]
fn a_machine_with_no_tolerance_has_no_such_rule() {
    let r = linuxcnc_contour().with_tolerance(None, true).run();
    assert!(r.status(RuleId::PathTolerance).is_none());
    assert!(!r.checks.iter().any(|c| c.rule == RuleId::PathTolerance));
}

#[test]
fn a_required_tolerance_that_is_not_a_length_is_not_checked() {
    for bad in [0.0, -0.01, f64::NAN, f64::INFINITY] {
        let r = judged(bad).run();
        assert!(matches!(status(&r, RuleId::PathTolerance), Status::NotChecked(_)), "{bad}");
        assert!(r.findings.is_empty());
    }
}
