//! Tests of rule `travel-limits`: end points and arc quarter points inside the stated stroke, with half an
//! output step of slack (0.0005 mm in G21, 0.00127 mm in G20). Pocket X runs 4.0..26.0 (written from
//! line 12 on; line 9 `G00 G43 H03 Z5.` writes no X, and `G28 X0 Y0` is a machine-frame rapid); line 16
//! `G01 X25.99 ...` is the first X past 20 and line 64 `G00 X26. Y4. Z5.` the first X26.
//! The inch contour's largest X is 1.7131 in (line 12).

use camcraft_gcode::readback::{RuleId, Status, Unit, HALF_STEP_MM_INCH, HALF_STEP_MM_METRIC};
use camcraft_gcode::{Dialect, IndexedA};

use super::rapid_in_stock::low_link;
use super::{fanuc_contour_inch, fanuc_pocket, has, insert_line, status, Case, WIDE};

const W: Option<(f64, f64)> = Some((-500.0, 500.0));

fn x_stroke(lo: f64, hi: f64) -> [Option<(f64, f64)>; 3] {
    [Some((lo, hi)), W, W]
}

#[test]
fn a_program_inside_the_stroke_passes() {
    let r = fanuc_pocket().with_travel([Some((0.0, 100.0)), Some((0.0, 100.0)), Some((-10.0, 10.0))]).run();
    assert_eq!(status(&r, RuleId::TravelLimits), Status::Pass);
}

#[test]
fn an_axis_with_no_stated_stroke_is_not_checked_not_passed() {
    let r = fanuc_pocket().with_travel([Some((0.0, 100.0)), Some((0.0, 100.0)), None]).run();
    assert_eq!(status(&r, RuleId::TravelLimits), Status::NotChecked("the machine states no travel for Z".to_string()));
    // A finding on a stated axis still fails.
    let r = fanuc_pocket().with_travel([Some((0.0, 20.0)), None, None]).run();
    assert_eq!(status(&r, RuleId::TravelLimits), Status::Fail);
}

#[test]
fn an_axis_that_no_move_writes_is_not_checked() {
    // The half circle with every Y word removed: Y is never known.
    let text = HALF_CIRCLE.replace(" Y0.", "");
    let r = half_circle(20.0).with_text(text).run();
    assert_eq!(status(&r, RuleId::TravelLimits), Status::NotChecked("no move of the program has a known Y".to_string()));
}

#[test]
fn a_program_written_exactly_at_the_limit_passes() {
    let r = fanuc_pocket().with_travel(x_stroke(4.0, 26.0)).run();
    assert_eq!(status(&r, RuleId::TravelLimits), Status::Pass, "{:#?}", r.findings);
    // The largest X word of the inch contour: its lead start (#7026).
    let top = 1.7193 * 25.4;
    let inch = fanuc_contour_inch();
    let r = inch.with_travel(x_stroke(-100.0, top)).run();
    assert_eq!(status(&r, RuleId::TravelLimits), Status::Pass, "{:#?}", r.findings);
}

#[test]
fn half_an_output_step_past_the_limit_passes_and_more_fails_in_mm() {
    let case = fanuc_pocket();
    let inside = case.with_travel(x_stroke(4.0, 26.0 - HALF_STEP_MM_METRIC * 0.8)).run();
    assert_eq!(status(&inside, RuleId::TravelLimits), Status::Pass, "{:#?}", inside.findings);
    let past = case.with_travel(x_stroke(4.0, 26.0 - HALF_STEP_MM_METRIC * 1.2)).run();
    assert!(has(&past, RuleId::TravelLimits, 64), "line 64 is the first X26.: {:#?}", past.findings);
    let first = past.findings.iter().filter(|f| f.rule == RuleId::TravelLimits).map(|f| f.line).min();
    assert_eq!(first, Some(64));
}

#[test]
fn half_an_output_step_past_the_limit_passes_and_more_fails_in_inch() {
    // The largest X word of the inch contour: its lead start (#7026).
    let top = 1.7193 * 25.4;
    let case = fanuc_contour_inch();
    let inside = case.with_travel(x_stroke(-100.0, top - HALF_STEP_MM_INCH * 0.8)).run();
    assert_eq!(status(&inside, RuleId::TravelLimits), Status::Pass, "{:#?}", inside.findings);
    let past = case.with_travel(x_stroke(-100.0, top - HALF_STEP_MM_INCH * 1.2)).run();
    assert!(has(&past, RuleId::TravelLimits, 12), "{:#?}", past.findings);
}

#[test]
fn a_program_past_the_stroke_fails_on_its_first_line_outside() {
    let r = fanuc_pocket().with_travel(x_stroke(0.0, 20.0)).run();
    assert!(has(&r, RuleId::TravelLimits, 16), "{:#?}", r.findings);
    let first = r.findings.iter().filter(|f| f.rule == RuleId::TravelLimits).map(|f| f.line).min();
    assert_eq!(first, Some(16));
    assert_eq!(status(&r, RuleId::TravelLimits), Status::Fail);
    assert!(r.blocks_post());
}

/// A half circle from (10, 0) to (-10, 0) through (0, 10): both end points have Y 0.
const HALF_CIRCLE: &str = "%
O0006 (HALF CIRCLE)
G21
G90 G17 G94 G54
T01 M6
G00 Z5.
G00 X10. Y0.
G01 Z-1. F100.
G03 X-10. Y0. I-10. J0. F300.
G00 Z5.
M30
%
";

fn half_circle(y_max: f64) -> Case {
    // No plan: only `travel-limits` is read here.
    Case::new(HALF_CIRCLE, Dialect::fanuc(), Unit::Millimeters, Vec::new()).with_travel([Some((-20.0, 20.0)), Some((-1.0, y_max)), W])
}

#[test]
fn an_arc_whose_quarter_point_leaves_the_stroke_fails() {
    // The quarter point (0, 10) is 0.001 mm past a stroke that ends at 9.999. A chord point of the
    // flattened arc (sagitta 0.002 mm) can lie under 9.999 and miss it.
    let r = half_circle(9.999).run();
    assert!(has(&r, RuleId::TravelLimits, 9), "{:#?}", r.findings);
    assert_eq!(status(&r, RuleId::TravelLimits), Status::Fail);
    assert_eq!(status(&half_circle(10.0).run(), RuleId::TravelLimits), Status::Pass);
}

#[test]
fn no_stated_travel_is_not_checked() {
    let r = fanuc_pocket().run();
    assert_eq!(status(&r, RuleId::TravelLimits), Status::NotChecked("the machine states no travel".to_string()));
    let bad = fanuc_pocket().with_travel([Some((10.0, 0.0)), None, None]).run();
    assert!(matches!(status(&bad, RuleId::TravelLimits), Status::NotChecked(w) if w.contains("not a range")));
}

#[test]
fn a_g53_rapid_is_not_judged_and_a_g53_feed_is() {
    let case = fanuc_pocket();
    let travel = [W, W, Some((-10.0, 10.0))];
    let rapid = case.with_text(insert_line(&case.text, 16, "G53 G00 Z50.")).with_travel(travel).run();
    assert_eq!(status(&rapid, RuleId::TravelLimits), Status::Pass, "{:#?}", rapid.findings);
    let feed = case.with_text(insert_line(&case.text, 16, "G53 G01 Z50. F100.")).with_travel(travel).run();
    assert!(has(&feed, RuleId::TravelLimits, 16), "{:#?}", feed.findings);
}

#[test]
fn a_program_that_turns_an_indexed_a_axis_is_not_checked_by_the_motion_rules() {
    // The low-link program (no canned cycle: the reader does not read a cycle at an A index).
    let mut case = low_link().with_travel(WIDE);
    case.options.indexed_a = Some(IndexedA::default());
    let mut case = case.with_text(insert_line(&case.text, 9, "G00 A90."));
    // #2224: a continuous A axis states no index, and turns the part all the same.
    for continuous in [false, true] {
        case.options.continuous_a = continuous;
        assert!(camcraft_gcode::parse_with(&case.text, &case.options).is_ok(), "the program reads");
        let r = case.run();
        for rule in [RuleId::RapidInStock, RuleId::Clearance, RuleId::TravelLimits] {
            assert!(matches!(status(&r, rule), Status::NotChecked(w) if w.contains("rotary")), "{rule:?}: {r:#?}");
        }
        assert!(!r.findings.iter().any(|f| matches!(f.rule, RuleId::RapidInStock | RuleId::Clearance | RuleId::TravelLimits)));
    }
}
