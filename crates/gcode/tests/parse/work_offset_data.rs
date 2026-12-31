//! `G10 L2 P<n>` work offset data (#4722): the program sets the machine origin of G54-G59, and the next moves in that offset use it.
//! Provenance: G10 L2 from the public FANUC milling operator manual ("Changing workpiece coordinate system") and RS-274/NGC (NISTIR 6556 §3.5.5). Programs are made up; expected values are by hand.
//! Gate map: covers camcraft_gcode::offset_data.

use camcraft_gcode::{Dialect, GcodeError, ParseOptions, ParsedSection, ReferencePositions, WorkOffset};
use camcraft_geometry::geometry::units::Unit;
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

/// The fanuc dialect with millimetres as the caller's unit (the issue program has no G21).
/// The tool starts at (10, 10, 50) in the work frame, so that `G0 X0 Y0` is a move.
fn fanuc_mm() -> ParseOptions {
    let dialect = Dialect {
        default_unit: Some(Unit::Millimeters),
        initial_position: Point3::new(10.0, 10.0, 50.0),
        ..Dialect::fanuc()
    };
    ParseOptions { dialect, ..Default::default() }
}

fn near(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

/// The machine position of the end of move `i` of `s`: section origin plus program position.
fn machine_end(s: &ParsedSection, i: usize) -> Point3 {
    let o = s.work_origin.unwrap_or_else(|| panic!("section {} has no work origin", s.index));
    let p = s.toolpath.moves[i].to;
    Point3::new(o.x + p.x, o.y + p.y, o.z + p.z)
}

/// Parse with `opts` and return the refusal (fail if it parses).
fn refused(nc: &str, opts: &ParseOptions) -> GcodeError {
    match parse_in_time(nc, opts) {
        Ok(p) => panic!("expected a refusal for {nc:?}, got {} sections", p.sections.len()),
        Err(e) => e,
    }
}

/// The issue program: N20 is at machine (-250, -150, -300) plus its program position.
#[test]
fn the_issue_program_moves_at_the_g10_origin() {
    let nc = "N10 G10 L2 P1 X-250. Y-150. Z-300.\nN20 G90 G54 G0 X0 Y0\nN30 G1 Z5. F100\n";
    let p = parse_in_time(nc, &fanuc_mm()).expect("G10 L2 P1 is read");
    assert_eq!(p.sections.len(), 1);
    let s = &p.sections[0];
    assert_eq!(s.work_offset, WorkOffset::G54);
    assert_eq!(s.work_origin, Some(Point3::new(-250.0, -150.0, -300.0)));
    assert_eq!(s.move_lines, vec![2, 3]);
    assert!(near(s.toolpath.moves[0].to, Point3::new(0.0, 0.0, 50.0)), "{:?}", s.toolpath.moves[0]);
    assert!(near(machine_end(s, 0), Point3::new(-250.0, -150.0, -250.0)));
    assert!(near(machine_end(s, 1), Point3::new(-250.0, -150.0, -295.0)));
}

/// P2 sets G55. The G54 to G55 change after a move uses the two program origins.
#[test]
fn g10_p2_sets_g55_and_the_frame_change_uses_it() {
    let nc = "G21 G90\nG10 L2 P1 X0 Y0 Z0\nG10 L2 P2 X100. Y0 Z-50.\nG54 G0 X10.\nG55 G0 X10.\n";
    let p = parse_in_time(nc, &ParseOptions::default()).expect("two program origins");
    assert_eq!(p.sections.len(), 2);
    let (a, b) = (&p.sections[0], &p.sections[1]);
    assert_eq!(a.work_origin, Some(Point3::ZERO));
    assert_eq!((b.work_offset, b.work_origin), (WorkOffset::G55, Some(Point3::new(100.0, 0.0, -50.0))));
    // Machine (10, 0, 0) is (-90, 0, 50) in G55.
    assert!(near(b.toolpath.moves[0].from, Point3::new(-90.0, 0.0, 50.0)), "{:?}", b.toolpath.moves[0]);
    // G0 X10. moves only X: machine (110, 0, 0).
    assert!(near(machine_end(b, 0), Point3::new(110.0, 0.0, 0.0)));
}

/// An omitted axis word keeps the current value of that axis.
#[test]
fn omitted_axis_words_keep_the_current_value() {
    let mut opts = ParseOptions::default();
    opts.references.wcs_origins[WorkOffset::G54.index()] = Some(Point3::new(10.0, 20.0, 30.0));
    let p = parse_in_time("G21 G90\nG10 L2 P1 Z-100.\nG0 X1.\n", &opts).expect("partial G10");
    assert_eq!(p.sections[0].work_origin, Some(Point3::new(10.0, 20.0, -100.0)));
    // With no known value for Y and Z, the origin stays unknown.
    let p = parse_in_time("G21 G90\nG10 L2 P1 X5.\nG0 X1.\n", &ParseOptions::default()).expect("partial G10");
    assert_eq!(p.sections[0].work_origin, None);
}

/// G10 values are in the program unit.
#[test]
fn g10_values_are_in_the_program_unit() {
    let p = parse_in_time("G20 G90\nG10 L2 P1 X1. Y2. Z-3.\nG0 X1.\n", &ParseOptions::default()).expect("inch G10");
    assert!(near(p.sections[0].work_origin.unwrap_or(Point3::ZERO), Point3::new(25.4, 50.8, -76.2)));
}

/// The precedence rule: a caller origin is the value at program start; a program
/// G10 for that offset replaces it from the G10 block on.
#[test]
fn a_program_g10_replaces_a_caller_origin_from_its_block_on() {
    let mut opts = ParseOptions::default();
    opts.references.wcs_origins[WorkOffset::G54.index()] = Some(Point3::new(1.0, 2.0, 3.0));
    let nc = "G21 G90 G54\nG0 X1. Y1. Z1.\nG10 L2 P1 X-250. Y-150. Z-300.\nG0 X0 Y0 Z0\n";
    let p = parse_in_time(nc, &opts).expect("caller origin, then G10");
    assert_eq!(p.sections.len(), 2);
    let (a, b) = (&p.sections[0], &p.sections[1]);
    assert_eq!(a.work_origin, Some(Point3::new(1.0, 2.0, 3.0)));
    assert!(near(machine_end(a, 0), Point3::new(2.0, 3.0, 4.0)));
    assert_eq!(b.work_origin, Some(Point3::new(-250.0, -150.0, -300.0)));
    // The tool stays at machine (2, 3, 4): that is (252, 153, 304) in the new G54.
    assert!(near(b.toolpath.moves[0].from, Point3::new(252.0, 153.0, 304.0)), "{:?}", b.toolpath.moves[0]);
    assert!(near(machine_end(b, 0), Point3::new(-250.0, -150.0, -300.0)));
    assert_eq!(b.move_lines, vec![4]);
}

/// A G10 of the active offset after a move needs its old origin to move the cursor.
#[test]
fn g10_of_the_active_offset_after_a_move_needs_the_old_origin() {
    let e = refused("G21 G90\nG0 X1.\nG10 L2 P1 X0 Y0 Z0\n", &ParseOptions::default());
    assert!(matches!(e, GcodeError::MissingReferencePosition { line: 3, .. }), "{e:?}");
}

fn assert_refused_on(e: &GcodeError, line: usize, words: &[&str]) {
    assert_eq!(e.line(), line, "{e}");
    let text = e.to_string();
    for w in words {
        assert!(text.contains(w), "{w:?} not in {text:?}");
    }
}

#[test]
fn a_p_outside_the_table_is_refused_by_line() {
    let fanuc = fanuc_mm();
    let e = refused("G90\nG10 L2 P7 X0 Y0 Z0\n", &fanuc);
    assert!(matches!(e, GcodeError::UnsupportedCode { .. }), "{e:?}");
    assert_refused_on(&e, 2, &["P7", "P1 to P6"]);
    let e = refused("G90\nG0 X0\nG10 L2 P0 X0\n", &fanuc);
    assert_refused_on(&e, 3, &["P0"]);
    let e = refused("G21 G90\nG10 L2 P1.5 X0\n", &ParseOptions::default());
    assert_refused_on(&e, 2, &["P1.5"]);
    // The extended offsets stay refused by name.
    let e = refused("G21 G90\nG54.1 P1\n", &ParseOptions::default());
    assert_refused_on(&e, 2, &["G54.1"]);
}

#[test]
fn a_g10_with_no_p_or_no_l_is_refused_by_line() {
    let e = refused("G21 G90\nG0 X0\nG10 L2 X0 Y0 Z0\n", &ParseOptions::default());
    assert_refused_on(&e, 3, &["G10", "P"]);
    let e = refused("G21 G90\nG10 P1 X0 Y0 Z0\n", &ParseOptions::default());
    assert_refused_on(&e, 2, &["G10", "L"]);
}

#[test]
fn l_values_that_are_not_read_are_refused_by_name() {
    for l in [1, 10, 11, 12, 20] {
        let nc = format!("G21 G90\nG10 L{l} P1 X0 Y0 Z0\n");
        let e = refused(&nc, &ParseOptions::default());
        assert!(matches!(e, GcodeError::UnsupportedCode { .. }), "{e:?}");
        assert_refused_on(&e, 2, &[&format!("G10 L{l}")]);
    }
}

#[test]
fn a_g10_with_a_motion_word_on_the_block_is_refused() {
    for g in ["G0", "G1", "G2", "G80", "G81"] {
        let nc = format!("G21 G90 F100\nG10 L2 P1 {g} X0 Y0 Z0\n");
        let e = refused(&nc, &ParseOptions::default());
        assert_refused_on(&e, 2, &["G10"]);
    }
    let e = refused("G21 G90\nG10 L2 P1 G28 X0\n", &ParseOptions::default());
    assert_refused_on(&e, 2, &[]);
}

#[test]
fn a_g10_while_a_canned_cycle_is_active_is_refused() {
    let nc = "G21 G90 G0 Z10.\nG81 X0 Y0 Z-5. R2. F100\nG10 L2 P1 X0 Y0 Z0\n";
    let e = refused(nc, &ParseOptions::default());
    assert!(matches!(e, GcodeError::InvalidModal { .. }), "{e:?}");
    assert_refused_on(&e, 3, &["G10", "canned cycle"]);
}

/// G10 L2 values are absolute: G91 on the block or before it is refused by name.
#[test]
fn a_g10_in_g91_is_refused_by_name() {
    let e = refused("G21 G91\nG10 L2 P1 X1.\n", &ParseOptions::default());
    assert_refused_on(&e, 2, &["G10", "G91"]);
    let e = refused("G21 G90\nG91 G10 L2 P1 X1.\n", &ParseOptions::default());
    assert_refused_on(&e, 2, &["G91"]);
}

/// A caller origin with no G10 is reported on the section too.
#[test]
fn a_caller_origin_with_no_g10_is_the_section_origin() {
    let mut references = ReferencePositions::default();
    references.wcs_origins[WorkOffset::G56.index()] = Some(Point3::new(5.0, 6.0, 7.0));
    let opts = ParseOptions { references, ..Default::default() };
    let p = parse_in_time("G21 G90 G56\nG0 X1.\n", &opts).expect("caller origin");
    assert_eq!(p.sections[0].work_origin, Some(Point3::new(5.0, 6.0, 7.0)));
}

/// The shared default `g53_origin` is not a known origin of one offset (#4722
/// review): a G10 of the active offset after a move does not use it as the old
/// value, and the section does not report it.
#[test]
fn the_shared_default_origin_is_not_a_known_origin() {
    let mut opts = ParseOptions::default();
    opts.references.g53_origin = Some(Point3::ZERO);
    let p = parse_in_time("G21 G90 G54\nG0 X1.\n", &opts).expect("the default lets the parse complete");
    assert_eq!(p.sections[0].work_origin, None);
    let e = refused("G21 G90 G54\nG0 X1.\nG10 L2 P1 X100. Y0 Z0\n", &opts);
    assert!(matches!(e, GcodeError::MissingReferencePosition { line: 3, .. }), "{e:?}");
    assert_refused_on(&e, 3, &["G10 L2 P1 after motion in G54"]);
}

/// A G10 of the active offset after a move that leaves the origin unknown is
/// refused: its stated axes move the frame by an amount that is not known.
#[test]
fn a_partial_g10_of_an_unknown_active_offset_after_a_move_is_refused() {
    let e = refused("G21 G90\nG0 X1.\nG10 L2 P1 X5.\n", &ParseOptions::default());
    assert!(matches!(e, GcodeError::MissingReferencePosition { line: 3, .. }), "{e:?}");
}

/// An offset that a G10 leaves unknown does not fall back to the shared default:
/// the frame change into it after a move is refused.
#[test]
fn an_offset_that_a_g10_leaves_unknown_does_not_use_the_shared_default() {
    let mut opts = ParseOptions::default();
    opts.references.g53_origin = Some(Point3::ZERO);
    let nc = "G21 G90 G54\nG0 X1.\nG55\nG0 X1.\nG10 L2 P1 X5.\nG54\nG0 X2.\n";
    let e = refused(nc, &opts);
    assert!(matches!(e, GcodeError::MissingReferencePosition { line: 6, .. }), "{e:?}");
}
