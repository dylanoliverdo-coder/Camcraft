//! False-pass cases found in review: a planned cut done at rapid or lifted over, a cut from an unknown
//! position, a wrong length offset or cycle kind. Each must fail with its rule id and line; a harmless
//! retrace must still pass. Pocket line 15 `G01 X4.01 Y4.01 Z-2.`, 16 `G01 X25.99 Y4.01 Z-2.` (a 21.98 mm row).

use camcraft_cl::cl::CycleKind;
use camcraft_gcode::readback::{RuleId, Status};

use super::{
    assert_clean, drop_line, fanuc_contour, fanuc_drill, fanuc_pocket, has, insert_line, mutate, status,
};

#[test]
fn a_planned_row_done_at_rapid_fails_coverage() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 16, "G01", "G00")).run();
    assert!(has(&r, RuleId::Coverage, 15), "{:#?}", r.findings);
    let wall = fanuc_contour();
    let r = wall.with_text(mutate(&wall.text, 17, "G01", "G00")).run();
    assert_eq!(status(&r, RuleId::Coverage), Status::Fail, "{:#?}", r.findings);
}

#[test]
fn a_planned_row_lifted_over_fails_coverage() {
    let case = fanuc_pocket();
    let t = drop_line(&case.text, 16);
    let t = insert_line(&t, 16, "G00 X4.01 Y4.01 Z5.");
    let t = insert_line(&t, 17, "G00 X25.99 Y4.01 Z5.");
    let t = insert_line(&t, 18, "G00 X25.99 Y4.01 Z-2.");
    let r = case.with_text(t).run();
    assert!(has(&r, RuleId::Coverage, 15), "{:#?}", r.findings);
}

/// Row 17 cut to X16.1 (55 %), a lift over to X24.9 (95 %), then the last 5 %: the start, the midpoint
/// (X15.0) and the end of the planned row all lie on cut moves, but 8.8 mm of it is not cut.
#[test]
fn a_row_cut_in_part_with_a_lift_over_the_rest_fails_coverage() {
    let case = fanuc_pocket();
    let t = mutate(&case.text, 16, "X25.99", "X16.1");
    let t = insert_line(&t, 17, "G00 X16.1 Y4.01 Z5.");
    let t = insert_line(&t, 18, "G00 X24.9 Y4.01 Z5.");
    let t = insert_line(&t, 19, "G00 X24.9 Y4.01 Z-2.");
    let t = insert_line(&t, 20, "G01 X25.99 Y4.01 Z-2. F400.");
    let r = case.with_text(t).run();
    assert!(has(&r, RuleId::Coverage, 15), "{:#?}", r.findings);
    assert!(r.blocks_post());
}

#[test]
fn a_cut_from_an_unknown_position_fails_plan_match() {
    // After G28 the read-back cannot place the start of the feed on line 28.
    let case = fanuc_pocket();
    let t = insert_line(&case.text, 26, "G91 G28 Z0.");
    let t = insert_line(&t, 27, "G90");
    let t = insert_line(&t, 28, "G01 X24.01 Y10.01 Z-2. F400.");
    let r = case.with_text(t).run();
    assert!(
        r.findings.iter().any(|f| f.rule == RuleId::PlanMatch && f.line == 28 && f.message.contains("cannot place")),
        "{:#?}",
        r.findings
    );
}

#[test]
fn a_retrace_along_a_planned_row_is_not_a_finding() {
    let case = fanuc_pocket();
    let t = insert_line(&case.text, 17, "G01 X10. Y4.01 Z-2.");
    let t = insert_line(&t, 18, "G01 X25.99 Y4.01 Z-2.");
    assert_clean(&case.with_text(t).run());
}

#[test]
fn a_wrong_or_missing_length_offset_fails_plan_match() {
    let case = fanuc_pocket();
    let r = case.with_text(mutate(&case.text, 9, "H03", "H05")).run();
    assert!(has(&r, RuleId::PlanMatch, 14), "{:#?}", r.findings);
    assert!(r.findings.iter().any(|f| f.message.contains("H5") && f.message.contains("H3")));
    let r = case.with_text(drop_line(&case.text, 9)).run();
    assert!(has(&r, RuleId::PlanMatch, 13), "{:#?}", r.findings);
}

#[test]
fn an_unstated_length_offset_is_not_checked() {
    let mut case = fanuc_pocket();
    case.ops[0].length_offset = None;
    let r = case.run();
    assert!(r.findings.is_empty() && r.passed());
    match status(&r, RuleId::PlanMatch) {
        Status::NotChecked(why) => assert!(why.contains("length offset"), "{why}"),
        other => panic!("plan-match is {other:?}"),
    }
}

#[test]
fn a_hole_with_the_wrong_cycle_kind_fails_plan_match() {
    let case = fanuc_drill();
    let r = case.with_text(mutate(&case.text, 15, "G81", "G85")).run();
    assert!(has(&r, RuleId::PlanMatch, 15), "{:#?}", r.findings);
    assert!(r.findings.iter().any(|f| f.message.contains("G85") && f.message.contains("G81")));
}

/// The drilling golden with both holes planned as `kind`, and both G81 words (lines 16 and 22) replaced.
fn holes_as(kind: CycleKind, word: &str) -> super::Case {
    let mut case = fanuc_drill();
    for c in &mut case.plan.ops[0].cycles {
        c.kind = kind;
    }
    let text = mutate(&mutate(&case.text, 15, "G81", word), 21, "G81", word);
    case.with_text(text)
}

#[test]
fn a_right_hand_tap_passes_and_a_reversed_tap_fails() {
    assert_clean(&holes_as(CycleKind::Tap, "G84").run());
    // G84 with the spindle reversed (line 10 M3 to M4) taps left-hand: a reversed tap. #5365: the
    // reader refuses that block by name, so the program no longer reaches `plan-match`: `readable`
    // fails at line 15 and the remaining rules are not checked. It never passes, and the refusal
    // names the tap and the direction on the block it read.
    let right = holes_as(CycleKind::Tap, "G84");
    let r = right.with_text(mutate(&right.text, 10, "M3", "M4")).run();
    assert!(!r.passed(), "{:#?}", r.findings);
    assert!(has(&r, RuleId::Readable, 15), "{:#?}", r.findings);
    assert!(
        r.findings.iter().any(|f| f.message.contains("G84") && f.message.contains("reverse (M4)")),
        "{:#?}",
        r.findings
    );
    // G74 (a left-hand tap word) is not read by this dialect: the program is not checked, never
    // passed. #5365: the refusal is the fanuc profile's own (it does not give G74 as a tapping
    // cycle), and it still names G74.
    let left = holes_as(CycleKind::Tap, "G74");
    let r = left.with_text(mutate(&left.text, 10, "M3", "M4")).run();
    assert!(r.unjudged().is_some_and(|w| w.contains("G74")), "{r:#?}");
}

#[test]
fn a_back_bore_is_written_feed_in_feed_out_only() {
    assert_clean(&holes_as(CycleKind::BackBore, "G85").run());
    let r = holes_as(CycleKind::BackBore, "G81").run();
    assert!(has(&r, RuleId::PlanMatch, 15), "{:#?}", r.findings);
}
