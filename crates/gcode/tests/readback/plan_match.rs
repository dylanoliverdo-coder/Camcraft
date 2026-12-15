//! Tests of rule `plan-match`: the clean goldens pass; each mutation fails with its rule id and line.
//! Line numbers are those of the Fanuc goldens: pocket 12 `G00 X4.51 Y4.61 Z5.` .. 15 `G01 X4.01 Y4.01 Z-2. F400.`;
//! contour 17 `G01 X0. Y-3. Z-2. F500.`, 18 `G02 X-3. Y0. Z-2. I0. J3. F500.`; drilling 21 the second `G81`.

use camcraft_cl::cl::{Move, MoveKind, Toolpath};
use camcraft_cl::geometry::Point3;
use camcraft_gcode::readback::{plan_op, OpFacts, PlanFrame, RuleId, Status, Unit};
use camcraft_gcode::{parse_with, Dialect, GcodeError};

use super::{
    assert_clean, fanuc_contour, fanuc_contour_inch, fanuc_drill, fanuc_pocket, has, insert_line, line_of,
    linuxcnc_contour, mutate, status, Case,
};

#[test]
fn the_clean_fanuc_pocket_passes() {
    assert_clean(&fanuc_pocket().run());
}

#[test]
fn the_clean_fanuc_drilling_passes() {
    assert_clean(&fanuc_drill().run());
}

#[test]
fn the_clean_fanuc_contour_passes() {
    assert_clean(&fanuc_contour().run());
}

#[test]
fn the_clean_inch_fanuc_contour_passes() {
    assert_clean(&fanuc_contour_inch().run());
}

#[test]
fn the_clean_linuxcnc_contour_passes() {
    assert_clean(&linuxcnc_contour().run());
}

#[test]
fn a_program_at_the_planned_depth_matches() {
    let case = fanuc_pocket();
    assert_clean(&case.with_text(mutate(&case.text, 15, "Z-2.", "Z-2.000")).run());
}

#[test]
fn a_deeper_cut_fails_plan_match_and_names_both_depths() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 15, "Z-2.", "Z-2.5")).run();
    assert!(has(&r, RuleId::PlanMatch, 15), "{:#?}", r.findings);
    let f = r.findings.iter().find(|f| f.line == 16 && f.rule == RuleId::PlanMatch).expect("finding");
    assert!(f.message.contains("Z-2.500") && f.message.contains("Z-2.000") && f.message.contains("Pocket1"), "{}", f.message);
    assert_eq!(status(&r, RuleId::PlanMatch), Status::Fail);
    assert!(r.blocks_post());
}

#[test]
fn a_cut_shifted_in_xy_at_a_legal_depth_fails() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 15, "X4.01", "X5.01")).run();
    assert!(has(&r, RuleId::PlanMatch, 15), "{:#?}", r.findings);
}

#[test]
fn a_wrong_tool_fails_plan_match_on_the_first_cut() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 8, "T03 M6", "T05 M6")).run();
    assert!(has(&r, RuleId::PlanMatch, 14), "{:#?}", r.findings);
    assert!(r.findings.iter().any(|f| f.message.contains("T5") && f.message.contains("T3")));
}

#[test]
fn a_wrong_work_offset_fails() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 6, "G54", "G55")).run();
    assert!(has(&r, RuleId::PlanMatch, 14), "{:#?}", r.findings);
    assert!(r.findings.iter().any(|f| f.message.contains("G55") && f.message.contains("G54")));
}

#[test]
fn a_wrong_unit_word_fails_on_its_line() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 3, "G21", "G20")).run();
    assert!(has(&r, RuleId::PlanMatch, 3), "{:#?}", r.findings);
}

#[test]
fn a_deeper_hole_fails_plan_match() {
    let case = fanuc_drill();
    let r = case.with_text(mutate(&case.text, 21, "Z-3.", "Z-4.")).run();
    assert!(has(&r, RuleId::PlanMatch, 21), "{:#?}", r.findings);
}

#[test]
fn a_shifted_hole_fails_plan_match() {
    let case = fanuc_drill();
    let r = case.with_text(mutate(&case.text, 21, "X30.", "X31.")).run();
    assert!(has(&r, RuleId::PlanMatch, 21), "{:#?}", r.findings);
}

#[test]
fn an_arc_with_the_sense_swapped_fails() {
    let case = fanuc_contour();
    let r = case.with_text(mutate(&case.text, 18, "G02", "G03")).run();
    assert!(has(&r, RuleId::PlanMatch, 18), "{:#?}", r.findings);
}

/// I0 to I1 on line 18 puts the centre at (1, 0): start radius sqrt(1 + 9) = 3.162, end radius 4.0.
/// The reader refuses a radius mismatch over 0.02 mm, so this is `readable`. I1 J4 puts the centre at
/// (1, 1) on the bisector of the chord: both radii are sqrt(17), the reader takes it, and the arc's middle
/// moves from (-2.121, -2.121) to (-1.915, -1.915): `plan-match`.
#[test]
fn an_arc_with_a_moved_centre_fails() {
    let case = fanuc_contour();
    let one = mutate(&case.text, 18, "I0.", "I1.");
    assert!(matches!(parse_with(&one, &case.options), Err(GcodeError::InvalidArc { line: 18, .. })));
    assert!(has(&case.with_text(one).run(), RuleId::Readable, 18));
    let both = mutate(&case.text, 18, "I0. J3.", "I1. J4.");
    let r = case.with_text(both).run();
    assert!(has(&r, RuleId::PlanMatch, 18), "{:#?}", r.findings);
}

#[test]
fn an_extra_cut_back_to_an_earlier_place_fails() {
    let case = fanuc_pocket();
    let r = case.with_text(insert_line(&case.text, 30, &line_of(&case.text, 15))).run();
    assert!(has(&r, RuleId::PlanMatch, 30), "{:#?}", r.findings);
}

#[test]
fn a_duplicated_cutting_line_is_not_a_finding() {
    // Known limit of the ordered cursor: the copy cuts nothing that the plan does not.
    let case = fanuc_pocket();
    assert_clean(&case.with_text(insert_line(&case.text, 16, &line_of(&case.text, 15))).run());
}

#[test]
fn machine_frame_rapids_are_judged_by_no_rule() {
    let case = fanuc_pocket();
    let g28: Vec<usize> = case.text.lines().enumerate().filter(|(_, l)| l.contains("G28")).map(|(i, _)| i + 1).collect();
    assert_eq!(g28.len(), 2);
    assert_clean(&case.run());
}

#[test]
fn a_feed_with_a_g53_word_is_judged() {
    let case = fanuc_pocket();
    let r = case.with_text(insert_line(&case.text, 16, "G53 G01 Z-50. F100.")).run();
    assert!(has(&r, RuleId::PlanMatch, 16), "{:#?}", r.findings);
}

/// Contour line 17 ends at the planned (0, -3), where the line y = -3 meets the arc of radius 3.
/// Y-3.009 is 0.009 mm from both; Y-3.02 is 0.020 mm from both. The mm tolerance is 0.010 mm.
#[test]
fn a_shift_of_9_micrometres_passes_in_mm() {
    let case = fanuc_contour();
    assert_clean(&case.with_text(mutate(&case.text, 17, "Y-3.", "Y-3.009")).run());
}

#[test]
fn a_shift_of_20_micrometres_fails_in_mm() {
    let case = fanuc_contour();
    let r = case.with_text(mutate(&case.text, 17, "Y-3.", "Y-3.02")).run();
    assert!(has(&r, RuleId::PlanMatch, 17), "{:#?}", r.findings);
}

/// Inch line 17 writes Y-0.1181 in = -2.99974 mm (planned -3). Y-0.1186 in = -3.01244 mm is 0.0124 mm
/// off; Y-0.1191 in = -3.02514 mm is 0.0251 mm off. The inch tolerance is 0.020 mm.
#[test]
fn a_shift_of_half_a_thousandth_passes_in_inch() {
    let case = fanuc_contour_inch();
    assert_clean(&case.with_text(mutate(&case.text, 17, "Y-0.1181", "Y-0.1186")).run());
}

#[test]
fn a_shift_of_one_thousandth_fails_in_inch() {
    let case = fanuc_contour_inch();
    let r = case.with_text(mutate(&case.text, 17, "Y-0.1181", "Y-0.1191")).run();
    assert!(has(&r, RuleId::PlanMatch, 17), "{:#?}", r.findings);
}

/// R100, 180 degrees, clockwise from (-100, 0) through (0, 100) to (100, 0) at Z-1, written as one G02.
/// The plan is the same arc as 280 straight CL moves (chord sagitta 100 (1 - cos(pi / 560)) = 0.0016 mm),
/// far more than the window of 64 plan moves.
fn large_arc(word: &str) -> Case {
    let text = format!(
        "%\nO0003\nG21\nG90 G17 G94 G54\nT01 M6\nG43 H01\nG00 Z5.\nG00 X-100. Y0.\nG01 Z-1. F100.\n{word} X100. Y0. I100. J0. F500.\nG00 Z5.\nM30\n%\n"
    );
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let mut moves = vec![Move::new(MoveKind::Plunge, p(-100.0, 0.0, 5.0), p(-100.0, 0.0, -1.0), Some(100.0))];
    let at = |k: u32| {
        let t = std::f64::consts::PI * (1.0 - f64::from(k) / 280.0);
        p(100.0 * t.cos(), 100.0 * t.sin(), -1.0)
    };
    let mut last = p(-100.0, 0.0, -1.0);
    for k in 1..=280 {
        let next = if k == 280 { p(100.0, 0.0, -1.0) } else { at(k) };
        moves.push(Move::new(MoveKind::Feed, last, next, Some(500.0)));
        last = next;
    }
    moves.push(Move::new(MoveKind::Rapid, last, p(100.0, 0.0, 5.0), None));
    let facts = OpFacts { name: "Arc", tool_number: 1, clearance_z: 5.0, retract_z: 5.0, work_offset: Some(1) };
    let plan = plan_op(&Toolpath::new(moves), &facts, &PlanFrame::IDENTITY).expect("plans");
    Case::new(&text, Dialect::fanuc(), Unit::Millimeters, vec![plan])
}

#[test]
fn a_large_arc_matches_past_the_window() {
    assert_clean(&large_arc("G02").run());
}

#[test]
fn a_large_arc_with_the_sense_swapped_fails() {
    let r = large_arc("G03").run();
    assert!(has(&r, RuleId::PlanMatch, 10), "{:#?}", r.findings);
}
