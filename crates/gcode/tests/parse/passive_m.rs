//! Passive M codes (#4723): a caller lists the machine M codes that move no axis, and each one is kept as an event at its line.
//! Provenance: RS-274/NGC (NISTIR 6556) and ISO 6983 M-word rules; the test programs and expected values are made up and worked out by hand.
//! Gate map: covers camcraft_gcode::passive_m.

use camcraft_gcode::{Dialect, GcodeError, ParseOptions, PassiveMEvent};
use camcraft_geometry::geometry::units::Unit;
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

/// The M codes that the parser reads itself (M98/M99 are refused as subprogram calls).
const READ_CODES: [u16; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 30, 88, 89, 98, 99];

fn opts(passive_m: &[u16]) -> ParseOptions {
    let dialect = Dialect { default_unit: Some(Unit::Millimeters), ..Dialect::rs274() };
    ParseOptions { dialect, passive_m: passive_m.to_vec(), ..Default::default() }
}

fn event(line: usize, code: u16, section: usize, after_move: Option<usize>) -> PassiveMEvent {
    PassiveMEvent { line, code, section, after_move }
}

const ISSUE_PROGRAM: &str = "N10 M11\nN20 G0 X10. Y10.\nN30 M10\n";

#[test]
fn issue_program_gives_one_move_and_two_events() {
    let p = parse_in_time(ISSUE_PROGRAM, &opts(&[10, 11])).expect("passive M10/M11");
    assert_eq!(p.line_map.len(), 1, "one move: {:?}", p.line_map);
    assert_eq!(p.line_map.moves_on_line(2).count(), 1);
    assert_eq!(p.sections[0].toolpath.moves[0].to, Point3::new(10.0, 10.0, 0.0));
    assert_eq!(p.passive_m, vec![event(1, 11, 0, None), event(3, 10, 0, Some(0))]);
}

#[test]
fn unlisted_m_code_is_refused_and_names_the_option() {
    let e = parse_in_time(ISSUE_PROGRAM, &opts(&[])).expect_err("M11 not listed");
    assert!(matches!(&e, GcodeError::UnsupportedCode { line: 1, code, .. } if code == "M11"), "{e:?}");
    let msg = e.to_string();
    assert!(msg.contains("passive_m") && msg.contains("--passive-m"), "{msg}");
    // A listed M10 does not let an unlisted M11 through.
    let e = parse_in_time(ISSUE_PROGRAM, &opts(&[10])).expect_err("M11 not listed");
    assert_eq!(e.line(), 1, "{e}");
}

#[test]
fn passive_m6_is_refused_by_name_before_parsing() {
    // The program is bad too (G999): the option check comes first.
    let e = parse_in_time("G999\n", &opts(&[6])).expect_err("M6 is read by the parser");
    assert!(
        matches!(&e, GcodeError::InvalidOptions { field, message } if field == "passive_m[0]" && message.contains("M6")),
        "{e:?}"
    );
}

#[test]
fn passive_m98_is_refused_by_name() {
    let e = parse_in_time(ISSUE_PROGRAM, &opts(&[10, 98])).expect_err("M98 is a subprogram call");
    assert!(
        matches!(&e, GcodeError::InvalidOptions { field, message } if field == "passive_m[1]" && message.contains("M98")),
        "{e:?}"
    );
}

#[test]
fn passive_code_on_a_motion_block_keeps_the_move_and_the_event() {
    let p = parse_in_time("G21 G90\nG1 X5. F100 M11\n", &opts(&[11])).expect("G1 with M11");
    assert_eq!(p.line_map.len(), 1);
    assert_eq!(p.line_map.moves_on_line(2).count(), 1);
    assert_eq!(p.sections[0].toolpath.moves[0].to, Point3::new(5.0, 0.0, 0.0));
    assert_eq!(p.passive_m, vec![event(2, 11, 0, Some(0))]);
}

#[test]
fn two_passive_codes_on_one_block_keep_written_order_and_a_repeat_is_refused() {
    let p = parse_in_time("G21\nM11 M10\n", &opts(&[10, 11])).expect("M11 M10");
    assert_eq!(p.passive_m, vec![event(2, 11, 0, None), event(2, 10, 0, None)]);
    assert_eq!(p.sections.len(), 1, "the event names a section that exists");
    assert!(p.line_map.is_empty());
    let e = parse_in_time("G21\nM10 M10\n", &opts(&[10])).expect_err("M10 twice");
    assert!(matches!(&e, GcodeError::InvalidModal { line: 2, message } if message.contains("M10")), "{e:?}");
}

#[test]
fn decimal_form_of_a_listed_code_is_not_passive() {
    // The lexer refuses a fractional M code before the passive list is read.
    let e = parse_in_time("G21\nM10.1\n", &opts(&[10])).expect_err("M10.1 is not M10");
    assert!(e.line() == 2 && e.to_string().contains("M10.1"), "{e:?}");
}

/// Each code 0..=999 is either read by the parser (refused as an option value)
/// or can be listed as passive. The hand-written list above must match.
#[test]
fn every_code_is_either_read_or_can_be_passive() {
    for code in 0..=999u16 {
        let nc = format!("G21\nM{code}\n");
        match parse_in_time(&nc, &opts(&[code])) {
            Ok(p) => {
                assert!(!READ_CODES.contains(&code), "M{code} is read by the parser but was accepted");
                assert_eq!(p.passive_m, vec![event(2, code, 0, None)], "M{code}");
            }
            Err(GcodeError::InvalidOptions { field, message }) => {
                assert!(READ_CODES.contains(&code), "M{code} refused as an option: {message}");
                assert_eq!(field, "passive_m[0]");
                assert!(message.contains(&format!("M{code}")), "{message}");
            }
            Err(e) => panic!("M{code}: unexpected refusal {e}"),
        }
    }
}
