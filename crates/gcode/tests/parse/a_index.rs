//! An indexed A axis (#5091): with `ParseOptions::indexed_a`, an A word alone on a block turns the
//! part about X (through the work offset's Y0 Z0), and each later move is stated in the part frame.
//! Provenance: RS-274 / ISO 841 (A turns about X, right-handed for the tool relative to the part);
//! the pose convention of `camcraft_cl::cl::pose` (axis = Rx(A) z); programs made up, values by hand.

use camcraft_cl::cl::Move;
use camcraft_gcode::{GcodeError, IndexedA, ParseOptions, ParsedProgram};
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

/// The program of the issue: one slot cut at A90, then the same slot at A0.
const SLOTS: &str = "\
G21 G90 G54 G0 X0 Y0 Z50.
S3000 M3
G0 A90.
G0 X10. Y5. Z2.
G1 Z-1. F200.
G1 X30.
G0 Z50.
G0 A0.
G0 X10. Y5. Z2.
G1 Z-1.
G1 X30.
G0 Z50.
M30
";

fn with_a(reversed: bool) -> ParseOptions {
    ParseOptions { indexed_a: Some(IndexedA { reversed }), ..Default::default() }
}

fn ok(nc: &str, o: &ParseOptions) -> ParsedProgram {
    parse_in_time(nc, o).unwrap_or_else(|e| panic!("refused {nc:?}: {e:?}"))
}

/// The moves of NC line `line` (1-based), with their section's index A.
fn moves_of(p: &ParsedProgram, line: usize) -> Vec<(Move, Option<f64>)> {
    p.line_map
        .entries
        .iter()
        .filter(|e| e.line == line)
        .map(|e| (p.sections[e.section].toolpath.moves[e.move_index], p.sections[e.section].index_a))
        .collect()
}

fn near(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

fn near3(a: Option<[f64; 3]>, b: [f64; 3]) -> bool {
    a.is_some_and(|a| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9))
}

#[test]
fn the_two_slots_are_the_same_cut_in_the_part_frame_90_degrees_apart() {
    let p = ok(SLOTS, &with_a(false));
    // Line 6 (G1 X30. at A90): the machine point (30, 5, -1) turned +90 about X is (30, 1, 5).
    let at90 = moves_of(&p, 6);
    assert_eq!(at90.len(), 1);
    let (m, a) = at90[0];
    assert_eq!(a, Some(90.0));
    assert!(near(m.from, Point3::new(10.0, 1.0, 5.0)) && near(m.to, Point3::new(30.0, 1.0, 5.0)), "{m:?}");
    assert!(near3(m.axis, [0.0, -1.0, 0.0]), "the tool direction at A90: {:?}", m.axis);
    // Line 11 (G1 X30. at A0): the 3-axis case, unchanged and with no axis.
    let at0 = moves_of(&p, 11);
    let (m, a) = at0[0];
    assert_eq!(a, None);
    assert!(near(m.from, Point3::new(10.0, 5.0, -1.0)) && near(m.to, Point3::new(30.0, 5.0, -1.0)), "{m:?}");
    assert_eq!(m.axis, None);
    // The A word moves no tool point: lines 3 and 8 have no move.
    assert!(moves_of(&p, 3).is_empty() && moves_of(&p, 8).is_empty());
    // Each index is its own section: the turn of the part is between sections.
    assert_ne!(p.line_map.entries.iter().find(|e| e.line == 6).map(|e| e.section), p.line_map.entries.iter().find(|e| e.line == 11).map(|e| e.section));
}

#[test]
fn the_first_move_after_the_turn_starts_at_the_turned_tool_point() {
    let p = ok(SLOTS, &with_a(false));
    // The tool waits at (0, 0, 50) while A turns to 90: in the part frame that is (0, -50, 0).
    let (m, _) = moves_of(&p, 4)[0];
    assert!(near(m.from, Point3::new(0.0, -50.0, 0.0)), "{m:?}");
    assert!(near(m.to, Point3::new(10.0, -2.0, 5.0)), "{m:?}");
}

#[test]
fn a_reversed_a_turns_the_other_way() {
    let p = ok(SLOTS, &with_a(true));
    let (m, a) = moves_of(&p, 6)[0];
    assert_eq!(a, Some(90.0));
    assert!(near(m.to, Point3::new(30.0, -1.0, -5.0)), "{m:?}");
    assert!(near3(m.axis, [0.0, 1.0, 0.0]), "{:?}", m.axis);
}

#[test]
fn without_the_option_the_a_word_is_refused_by_line() {
    let e = parse_in_time(SLOTS, &ParseOptions::default());
    assert!(matches!(e, Err(GcodeError::UnsupportedCode { line: 3, .. })), "{e:?}");
}

#[test]
fn a_with_x_y_or_z_on_one_block_is_refused_by_line() {
    for block in ["G1 X20. A45. F200.", "G0 Z5. A10.", "G1 A45. Y1. F200."] {
        let nc = format!("G21 G90 G0 X0 Y0 Z50.\n{block}\n");
        let e = parse_in_time(&nc, &with_a(false));
        assert!(matches!(e, Err(GcodeError::UnsupportedCode { line: 2, .. })), "{block}: {e:?}");
    }
}

#[test]
fn b_and_c_words_stay_refused_with_the_option() {
    for word in ["B30.", "C90."] {
        let nc = format!("G21 G90 G0 X0 Y0 Z50.\nG0 {word}\n");
        let e = parse_in_time(&nc, &with_a(false));
        assert!(matches!(e, Err(GcodeError::UnsupportedCode { line: 2, .. })), "{word}: {e:?}");
    }
}

#[test]
fn an_arc_or_a_cycle_at_an_index_other_than_zero_is_refused_by_line() {
    let arc = "G21 G90 G0 X0 Y0 Z50.\nG0 A90.\nG0 X10. Y0 Z2.\nG2 X20. Y0 I5. J0 F200.\n";
    let e = parse_in_time(arc, &with_a(false));
    assert!(matches!(e, Err(GcodeError::UnsupportedCode { line: 4, .. })), "{e:?}");
    let cycle = "G21 G90 G0 X0 Y0 Z50.\nG0 A90.\nG81 X10. Y0 Z-3. R2. F100.\n";
    let e = parse_in_time(cycle, &with_a(false));
    assert!(matches!(e, Err(GcodeError::UnsupportedCode { line: 3, .. })), "{e:?}");
    // At A0 both read as before.
    ok("G21 G90 G0 X0 Y0 Z50.\nG0 A0.\nG0 X10. Y0 Z2.\nG2 X20. Y0 I5. J0 F200.\nG81 X10. Y0 Z-3. R2. F100.\nG80\n", &with_a(false));
}

#[test]
fn an_incremental_a_adds_to_the_index() {
    let nc = "G21 G90 G0 X0 Y0 Z50.\nG91 G0 A45.\nG0 A45.\nG90 G1 X10. F200.\n";
    let p = ok(nc, &with_a(false));
    assert_eq!(moves_of(&p, 4)[0].1, Some(90.0));
}

/// The review of #5094: an A word is read in one place, before any
/// handler. A block that carries an A word and anything but G0 or G1,
/// G90 or G91, F, S, M and N is refused by line, so no handler can drop
/// the A word and leave the index where it was.
#[test]
fn an_a_word_beside_any_other_code_is_refused_by_line_before_its_handler() {
    let fanuc = ParseOptions { dialect: camcraft_gcode::Dialect::fanuc(), ..with_a(false) };
    for block in [
        "G4 P1. A90.",
        "G4 X1. A90.",
        "G80 A90.",
        "G17 A90.",
        "G40 A90.",
        "G43 H1 A90.",
        "G49 A90.",
        "G54 A90.",
        "G98 A90.",
        "G61 A90.",
        "G20 A90.",
        "G28 A90.",
        "G53 A90.",
        "M6 T1 A90.",
        "T1 A90.",
    ] {
        for o in [&with_a(false), &fanuc] {
            let nc = format!("G21 G90 G0 X0 Y0 Z50.\n{block}\nG0 X10. Y5. Z2.\n");
            let e = parse_in_time(&nc, o);
            assert!(
                matches!(&e, Err(GcodeError::UnsupportedCode { line: 2, reason, .. }) if reason.contains("A word")),
                "{block} ({:?}): {e:?}",
                o.dialect
            );
        }
    }
    // The words the index reads beside an A stay allowed.
    for block in ["G0 A90.", "G1 A90. F100.", "G91 G0 A90.", "A90.", "N20 G0 A90. M8", "S2000 M3 G0 A90."] {
        let p = ok(&format!("G21 G90 G0 X0 Y0 Z50.\n{block}\nG90 G0 X10. Y5. Z2.\n"), &with_a(false));
        assert_eq!(moves_of(&p, 3).first().map(|m| m.1), Some(Some(90.0)), "{block}");
    }
}
