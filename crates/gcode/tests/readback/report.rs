//! Tests of the report and of rule `readable`: rule ids, the reader error split, the finding cap.

use camcraft_gcode::readback::{machine_frame_words, RuleId, Status, REPORT_CAP};
use camcraft_gcode::{parse_with, CutterRadii, GcodeError};

use super::{fanuc_pocket, has, insert_line, mutate, status};

#[test]
fn every_rule_id_round_trips() {
    for rule in RuleId::ALL {
        assert_eq!(RuleId::from_id(rule.id()), Some(rule));
    }
    assert_eq!(RuleId::from_id("no-such-rule"), None);
    assert_eq!(RuleId::PlanMatch.id(), "plan-match");
}

#[test]
fn a_word_with_no_value_fails_readable_on_its_line() {
    let case = fanuc_pocket();
    let text = mutate(&case.text, 15, "Y4.01", "Y");
    assert!(matches!(parse_with(&text, &case.options), Err(GcodeError::Syntax { line: 15, .. })));
    let r = case.with_text(text).run();
    assert!(has(&r, RuleId::Readable, 15), "{:#?}", r.findings);
    assert_eq!(r.findings.len(), 1);
    assert!(r.findings[0].message.starts_with("\"G01 X4.01 Y Z-2. F400.\": "), "{}", r.findings[0].message);
    assert_eq!(status(&r, RuleId::Readable), Status::Fail);
    assert_eq!(r.checks.len(), RuleId::ALL.len() - 1, "no tolerance is stated: no path-tolerance rule");
    for c in r.checks.iter().filter(|c| c.rule != RuleId::Readable) {
        assert!(matches!(c.status, Status::NotChecked(_)), "{:?}", c.rule);
    }
    assert!(r.blocks_post());
}

#[test]
fn a_refused_cutter_compensation_fails_readable_on_its_line() {
    let case = fanuc_pocket();
    let text = insert_line(&case.text, 14, "G18 G41 X4. Y4.");
    assert!(matches!(parse_with(&text, &case.options), Err(GcodeError::CutterComp { line: 14, .. })));
    let r = case.with_text(text).run();
    assert!(has(&r, RuleId::Readable, 14), "{:#?}", r.findings);
    assert_eq!(r.findings.len(), 1);
    assert!(r.findings[0].message.contains("cutter radius compensation"), "{}", r.findings[0].message);
    assert_eq!(status(&r, RuleId::Readable), Status::Fail);
    assert!(!r.passed());
    assert!(r.blocks_post());
}

#[test]
fn a_cutter_comp_reader_error_fails_readable_on_its_line() {
    let mut case = fanuc_pocket();
    case.options.cutter_radii = CutterRadii { d_registers: vec![(1, 2.0)], tool_radii: Vec::new() };
    let text = "G21 G90 G17\nG0 X20. Y0. Z0.\nG3 G41 X0. Y20. I-20. J0. D1 F300\nM30\n".to_string();
    assert!(matches!(parse_with(&text, &case.options), Err(GcodeError::CutterComp { line: 3, .. })));
    let r = case.with_text(text).run();
    assert!(has(&r, RuleId::Readable, 3), "{:#?}", r.findings);
    assert_eq!(status(&r, RuleId::Readable), Status::Fail);
    assert!(r.blocks_post());
}

#[test]
fn an_unread_word_makes_every_rule_not_checked_with_its_line() {
    let case = fanuc_pocket();
    let text = insert_line(&case.text, 14, "G65 P9000");
    assert!(matches!(parse_with(&text, &case.options), Err(GcodeError::UnsupportedCode { line: 14, .. })));
    let r = case.with_text(text).run();
    assert!(r.findings.is_empty());
    assert_eq!(r.checks.len(), RuleId::ALL.len() - 1, "no tolerance is stated: no path-tolerance rule");
    for c in &r.checks {
        match &c.status {
            Status::NotChecked(why) => assert!(why.contains("line 14"), "{why}"),
            other => panic!("{:?} is {other:?}", c.rule),
        }
    }
    assert!(r.passed());
    assert!(r.unjudged().is_some_and(|w| w.contains("G65")));
}

#[test]
fn g530_and_g28_1_are_not_machine_frame_words() {
    assert!(machine_frame_words("G91 G28 Z0"));
    assert!(machine_frame_words("G28 X0 Y0"));
    assert!(machine_frame_words("G53 G0 Z0"));
    assert!(machine_frame_words("G0 G053 Z0"));
    assert!(machine_frame_words("g30 z0"));
    assert!(!machine_frame_words("G00 G530 Z0"));
    assert!(!machine_frame_words("G28.1 Z0"));
    assert!(!machine_frame_words("G30.1"));
    assert!(!machine_frame_words("G00 X0 (G53)"));
    assert!(!machine_frame_words("G00 X0 ; G28"));
}

#[test]
fn the_report_is_capped_and_counts_the_rest() {
    let case = fanuc_pocket();
    let at = case.text.lines().position(|l| l == "M9").expect("the pocket has M9") + 1;
    let mut text = case.text.clone();
    for i in 0..100 {
        text = insert_line(&text, at + i, &format!("G01 X{}. Y100. Z-2. F400.", 100 + i));
    }
    let r = case.with_text(text).run();
    assert_eq!(r.findings.len(), REPORT_CAP);
    assert_eq!(r.more, 60);
    assert!(r.findings.iter().all(|f| f.rule == RuleId::PlanMatch));
    assert_eq!(r.findings[0].line, at, "sorted by line");
    assert_eq!(status(&r, RuleId::Coverage), Status::Pass);
}
