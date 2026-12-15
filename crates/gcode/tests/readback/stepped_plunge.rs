//! Tests of rule `coverage` on a stepped plunge at one XY (#6558): feed down, rapid up, rapid down, feed down
//! again, as the tab entry of the catalog case `2d/contour-tabs` posts it. Each later feed retraces the column
//! of the feed before it; the walk must still match each planned step to its own read feed, in order.

use camcraft_gcode::readback::{RuleId, Status};
use camcraft_gcode::Dialect;

use super::{drop_line, golden_plan_at, has, mutate, status, Case};
use camcraft_gcode::readback::Unit;

/// The plan: three plunges at X10 Y10 to Z4, Z2 and Z0 with rapids between them, then one feed along X.
const STEPPED_CL: &str = "\
; HSMW-CL v2 scale=0.001mm moves=10
START 10000 10000 15000
Rapid 10000 10000 11000
Plunge 10000 10000 4000 F300000
Rapid 10000 10000 8000
Rapid 10000 10000 6000
Plunge 10000 10000 2000 F300000
Rapid 10000 10000 8000
Rapid 10000 10000 4000
Plunge 10000 10000 0 F300000
Feed 30000 10000 0 F1200000
Rapid 30000 10000 15000
";

/// The program of that plan, in the form of the contour-tabs post (lines 70 to 77 of that program).
const STEPPED_NC: &str = "\
%
O0001
G21
G90 G17 G94 G54 G40 G49 G80
T02 M6
G43 H02
S6000 M3
G00 Z15.
G00 X10. Y10. Z15.
G00 X10. Y10. Z11.
G01 X10. Y10. Z4. F300.
G00 X10. Y10. Z8.
G00 X10. Y10. Z6.
G01 X10. Y10. Z2. F300.
G00 X10. Y10. Z8.
G00 X10. Y10. Z4.
G01 X10. Y10. Z0. F300.
G01 X30. Y10. Z0. F1200.
G00 X30. Y10. Z15.
M5
M30
%
";

fn stepped() -> Case {
    Case::new(STEPPED_NC, Dialect::fanuc(), Unit::Millimeters, vec![golden_plan_at(STEPPED_CL, "Contour1", 2, 15.0, 15.0)])
}

/// The one `coverage` finding names the planned step to Z2 and is after the feed to Z4 (line 11).
fn assert_misses_the_z2_step(case: &Case) {
    let r = case.run();
    assert!(has(&r, RuleId::Coverage, 11), "{:#?}", r.findings);
    let cov: Vec<_> = r.findings.iter().filter(|f| f.rule == RuleId::Coverage).collect();
    assert_eq!(cov.len(), 1, "{cov:#?}");
    assert!(cov[0].message.contains("after line 11") && cov[0].message.contains("X10.000 Y10.000 Z2.000"), "{}", cov[0].message);
    assert!(!cov[0].message.contains("planned moves after it"), "only the Z2 step is missing: {}", cov[0].message);
    assert!(r.blocks_post());
}

#[test]
fn a_stepped_plunge_at_one_xy_passes_coverage() {
    let r = stepped().run();
    assert!(r.findings.iter().all(|f| f.rule != RuleId::Coverage), "{:#?}", r.findings);
    assert_eq!(status(&r, RuleId::Coverage), Status::Pass);
    assert_eq!(status(&r, RuleId::PlanMatch), Status::Pass);
}

#[test]
fn a_stepped_plunge_with_a_missing_step_fails_coverage() {
    // Lines 13 to 15 are the rapid down to Z6, the feed to Z2 and the rapid up: the Z2 step is not cut.
    let case = stepped();
    let text = drop_line(&drop_line(&drop_line(&case.text, 15), 14), 13);
    assert_misses_the_z2_step(&case.with_text(text));
}

#[test]
fn a_stepped_plunge_with_one_step_at_rapid_fails_coverage() {
    // Line 14 is the feed to Z2; at rapid it cuts nothing.
    let case = stepped();
    assert_misses_the_z2_step(&case.with_text(mutate(&case.text, 14, "G01", "G00")));
}
