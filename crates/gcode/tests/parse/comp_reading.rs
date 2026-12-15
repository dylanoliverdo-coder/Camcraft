//! The stated D reading of a simulated program (#4784): radius (control) and wear readings of
//! the same G41 text, and the refusal of a D word that names a tool other than the cutting one.
//! Provenance: G40/G41/G42 and the D register from RS-274/NGC (NISTIR 6556 §3.5.16); the
//! contours are invented and each expected point is worked by hand from the NC words.
//! Gate map: covers camcraft_gcode::comp_reading.

use camcraft_gcode::{check_span_tools, CutterRadii, DReading, GcodeError, ParseOptions};

use crate::cutter_comp::{assert_centre_path, line};
use crate::parse_in_time;

/// T4 cuts a G41 corner with `d` (a D word or none) from (5, -5) up to (5, 0), left to (0, 0)
/// and down to (0, -5).
fn corner(d: &str) -> String {
    format!("G21 G90 G17\nT4 M6\nG0 X5. Y-5. Z0.\nG1 G41 {d} X5. Y0. F300\nX0.\nG40 X0. Y-5.\nM30\n")
}

const TOOLS: [(u32, f64); 2] = [(4, 1.5), (7, 2.0)];

fn stated(reading: DReading) -> ParseOptions {
    ParseOptions { cutter_radii: reading.radii(&TOOLS), ..Default::default() }
}

#[test]
fn the_reading_names_are_radius_and_wear_and_nothing_else() {
    assert_eq!(DReading::from_name("radius"), Some(DReading::Radius));
    assert_eq!(DReading::from_name("wear"), Some(DReading::Wear));
    assert_eq!(DReading::from_name("control"), None);
    assert_eq!(DReading::from_name(""), None);
}

#[test]
fn the_radius_reading_binds_d_n_and_t_n_to_the_tool_radius() {
    let want = vec![(4, 1.5), (7, 2.0)];
    assert_eq!(DReading::Radius.radii(&TOOLS), CutterRadii { d_registers: want.clone(), tool_radii: want });
    let zero = vec![(4, 0.0), (7, 0.0)];
    assert_eq!(DReading::Wear.radii(&TOOLS), CutterRadii { d_registers: zero.clone(), tool_radii: zero });
}

/// Radius reading: the contour is offset by T4's 1.5 mm, with D4 and with no D word alike.
#[test]
fn the_radius_reading_offsets_the_contour_by_the_tool_radius() {
    for d in ["D4", ""] {
        let p = parse_in_time(&corner(d), &stated(DReading::Radius)).expect("the radius reading parses");
        assert_centre_path(&p, 4, 6, &[
            line(4, (5.0, -5.0), (5.0, -1.5)),
            line(5, (5.0, -1.5), (0.0, -1.5)),
            line(6, (0.0, -1.5), (0.0, -5.0)),
        ]);
        check_span_tools(&p, &TOOLS).expect("D4 names the cutting tool");
    }
}

/// Wear reading: the programmed path is the cutter centre, unchanged.
#[test]
fn the_wear_reading_keeps_the_programmed_path() {
    let p = parse_in_time(&corner("D4"), &stated(DReading::Wear)).expect("the wear reading parses");
    assert_centre_path(&p, 4, 6, &[
        line(4, (5.0, -5.0), (5.0, 0.0)),
        line(5, (5.0, 0.0), (0.0, 0.0)),
        line(6, (0.0, 0.0), (0.0, -5.0)),
    ]);
    check_span_tools(&p, &TOOLS).expect("no offset span under the wear reading");
}

/// D7 while T4 cuts: the parser offsets by T7's radius; the check refuses it on the engage line.
#[test]
fn a_d_word_of_another_tool_is_refused_under_the_radius_reading() {
    let p = parse_in_time(&corner("D7"), &stated(DReading::Radius)).expect("D7 is a set register");
    match check_span_tools(&p, &TOOLS) {
        Err(GcodeError::CutterComp { line: 4, message }) => {
            assert!(message.contains("T4") && message.contains("D word names a different tool"), "{message}");
        }
        other => panic!("expected the D7 refusal on line 4, got {other:?}"),
    }
}

/// A D number with no tool stays unset and is refused by the parser.
#[test]
fn a_d_number_with_no_tool_is_unset() {
    let err = parse_in_time(&corner("D9"), &stated(DReading::Radius)).expect_err("D9 has no tool");
    assert!(err.to_string().contains("the D9 register is unset"), "{err}");
}
