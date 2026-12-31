//! FANUC G80 in the canned-cycle group (#4721): a G80 block with axis words cancels the cycle and moves in the group 01 mode.
//! Provenance: the FANUC milling G-code table (modal groups 01 and 09) and RS-274/NGC (NISTIR 6556 §3.5.16) for the NGC refusal; programs made up, values by hand.

use camcraft_cl::cl::{Move, MoveKind};
use camcraft_gcode::{Dialect, GcodeError, MotionMode, ParseOptions, ParsedProgram};
use camcraft_geometry::geometry::units::Unit;
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

/// The program of the issue, as written (no G21: the options give mm).
const ISSUE: &str = "\
N10 G90 G0 X0 Y0 Z5.
N20 G81 X10. Y10. Z-3. R1. F100.
N30 X20.
N40 G80 G0 Z25.
";

fn options(dialect: Dialect) -> ParseOptions {
    ParseOptions {
        dialect: Dialect { default_unit: Some(Unit::Millimeters), ..dialect },
        ..Default::default()
    }
}

fn fanuc(nc: &str) -> Result<ParsedProgram, GcodeError> {
    parse_in_time(nc, &options(Dialect::fanuc()))
}

fn fanuc_ok(nc: &str) -> ParsedProgram {
    match fanuc(nc) {
        Ok(p) => p,
        Err(e) => panic!("fanuc refused {nc:?}: {e:?}"),
    }
}

/// The moves that NC line `line` (1-based) emitted.
fn moves_of_line(p: &ParsedProgram, line: usize) -> Vec<Move> {
    p.line_map
        .entries
        .iter()
        .filter(|e| e.line == line)
        .map(|e| p.sections[e.section].toolpath.moves[e.move_index])
        .collect()
}

/// (kind, from, to, feed) of the one move of `line`; fail if the line has not exactly one.
fn one_move(p: &ParsedProgram, line: usize) -> (MoveKind, Point3, Point3, Option<f64>) {
    let moves = moves_of_line(p, line);
    assert_eq!(moves.len(), 1, "line {line}: {moves:?}");
    let m = &moves[0];
    (m.kind, m.from, m.to, m.feed)
}

#[test]
fn issue_program_parses_and_n40_is_one_rapid_to_z25() {
    let p = fanuc_ok(ISSUE);
    assert_eq!(p.sections[0].toolpath.cycles.len(), 2);
    // G98: the holes end at the initial level Z5 over X20 Y10.
    let rapid = (MoveKind::Rapid, Point3::new(20.0, 10.0, 5.0), Point3::new(20.0, 10.0, 25.0), None);
    assert_eq!(one_move(&p, 4), rapid);
    assert_eq!(p.final_modal.motion, MotionMode::Rapid);
}

#[test]
fn g80_alone_moves_in_the_group_01_mode_before_the_cycle() {
    let after_g0 = fanuc_ok("G21 G90\nG0 X0 Y0 Z5.\nG81 X10. Y10. Z-3. R1. F100.\nG80 Z25.\n");
    let rapid = (MoveKind::Rapid, Point3::new(10.0, 10.0, 5.0), Point3::new(10.0, 10.0, 25.0), None);
    assert_eq!(one_move(&after_g0, 4), rapid);

    // G81 takes the modal F200; the G80 block feeds at F200 in G1.
    let after_g1 = fanuc_ok("G21 G90\nG0 X0 Y0 Z5.\nG1 Z4. F200.\nG81 X10. Y10. Z-3. R1.\nG80 Z25.\n");
    let feed = (MoveKind::Feed, Point3::new(10.0, 10.0, 4.0), Point3::new(10.0, 10.0, 25.0), Some(200.0));
    assert_eq!(one_move(&after_g1, 5), feed);
    assert_eq!(after_g1.final_modal.motion, MotionMode::Linear);
}

#[test]
fn g80_with_axis_words_and_no_group_01_mode_refuses() {
    let e = fanuc("G21 G90\nG81 X10. Y10. Z-3. R1. F100.\nG80 Z25.\n");
    assert!(matches!(e, Err(GcodeError::InvalidModal { line: 3, .. })), "{e:?}");
}

#[test]
fn g0_and_g80_on_one_block_in_both_orders() {
    let base = "G21 G90\nG0 X0 Y0 Z5.\nG81 X10. Y10. Z-3. R1. F100.\n";
    let rapid = (MoveKind::Rapid, Point3::new(10.0, 10.0, 5.0), Point3::new(5.0, 10.0, 5.0), None);
    for block in ["G0 X5. G80\n", "G80 G0 X5.\n"] {
        let p = fanuc_ok(&format!("{base}{block}"));
        assert_eq!(one_move(&p, 4), rapid, "{block}");
        assert_eq!(p.sections[0].toolpath.cycles.len(), 1, "{block}");
    }
    // The cycle stops on the G80 block, so a plane change on it is permitted.
    fanuc_ok(&format!("{base}G80 G18\n"));
}

#[test]
fn ngc_dialect_still_refuses_n40_by_line_number() {
    let ngc = options(Dialect::rs274());
    let e = parse_in_time(ISSUE, &ngc);
    assert!(matches!(e, Err(GcodeError::InvalidModal { line: 4, .. })), "{e:?}");
    let e = parse_in_time("G21 G90\nG0 X0 Y0 Z5.\nG81 X10. Y10. Z-3. R1. F100.\nG0 X5. G80\n", &ngc);
    assert!(matches!(e, Err(GcodeError::InvalidModal { line: 4, .. })), "{e:?}");
}

#[test]
fn g80_clears_the_cycle_state() {
    // A bare X30. after G80 is a rapid in G0, not a third hole.
    let p = fanuc_ok(&format!("{ISSUE}N50 X30.\nN60 G81 X40. Y10. Z-2. R1.\n"));
    let tp = &p.sections[0].toolpath;
    assert_eq!(tp.cycles.len(), 3);
    let rapid = (MoveKind::Rapid, Point3::new(20.0, 10.0, 25.0), Point3::new(30.0, 10.0, 25.0), None);
    assert_eq!(one_move(&p, 5), rapid);
    // The new cycle starts a new series: its G98 initial level is Z25.
    let c = tp.cycles[2];
    assert_eq!((c.xy.x, c.xy.y, c.r_z, c.bottom_z), (40.0, 10.0, 1.0, -2.0));
    assert_eq!(moves_of_line(&p, 6).last().map(|m| m.to), Some(Point3::new(40.0, 10.0, 25.0)));

    // R and Z are not sticky over G80.
    let e = fanuc(&format!("{ISSUE}N50 G81 X40. Y10.\n"));
    assert!(matches!(e, Err(GcodeError::InvalidCycle { line: 5, .. })), "{e:?}");
}

/// Every canned-cycle code that this parser runs: G80 and each of them are both in group 09.
const CYCLE_CODES: [&str; 8] = ["G73", "G81", "G82", "G83", "G84", "G85", "G86", "G89"];

#[test]
fn g80_and_a_canned_cycle_on_one_block_refuse_by_line_in_both_orders() {
    // Two codes of one modal group on one block: the block must not drill, so it is refused.
    for code in CYCLE_CODES {
        let extra = match code {
            "G73" | "G83" => " Q1.",
            "G82" | "G89" => " P1.",
            _ => "",
        };
        let words = format!("X10. Y10. Z-3. R1. F100.{extra}");
        // The same block without G80 is a good cycle, so the refusal below is for the G80.
        let start = "G21 G90 G0 Z5. S1000 M3\n";
        assert_eq!(fanuc_ok(&format!("{start}{code} {words}\n")).sections[0].toolpath.cycles.len(), 1, "{code}");
        for block in [format!("{code} G80 {words}"), format!("G80 {code} {words}")] {
            let e = fanuc(&format!("{start}{block}\n"));
            assert!(matches!(e, Err(GcodeError::InvalidModal { line: 2, .. })), "{block}: {e:?}");
        }
    }
}

#[test]
fn g80_with_g1_g2_and_g3_on_one_block_still_moves() {
    let base = "G21 G90\nG0 X0 Y0 Z5.\nG1 Z4. F200.\nG81 X10. Y10. Z-3. R1.\n";
    let p = fanuc_ok(&format!("{base}G80 G1 X5.\n"));
    let feed = (MoveKind::Feed, Point3::new(10.0, 10.0, 4.0), Point3::new(5.0, 10.0, 4.0), Some(200.0));
    assert_eq!(one_move(&p, 5), feed);
    assert_eq!(p.final_modal.motion, MotionMode::Linear);
    for (code, mode) in [("G2", MotionMode::ArcCw), ("G3", MotionMode::ArcCcw)] {
        let p = fanuc_ok(&format!("{base}{code} G80 X10. Y0. I0. J-5.\n"));
        assert_eq!(p.sections[0].toolpath.cycles.len(), 1, "{code}");
        assert_eq!(p.final_modal.motion, mode, "{code}");
        assert_eq!(moves_of_line(&p, 5).last().map(|m| m.to), Some(Point3::new(10.0, 0.0, 4.0)), "{code}");
    }
}
