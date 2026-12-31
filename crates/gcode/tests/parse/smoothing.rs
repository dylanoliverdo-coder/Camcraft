//! Corner smoothing words and the Haas G80 group (#9044): G187 and G5.1 move nothing and are kept as events; G80 can stand beside a motion code.
//! Provenance: the Haas mill G-code list (G80 group 09, G187 group 00) and the words of `assets/posts/{haas,fanuc,doosan-dnm}.cps`; programs made up, values by hand.

use camcraft_gcode::{
    Dialect, GcodeError, MotionMode, ParseOptions, ParsedProgram, PathControlMode, PathToleranceEvent, SmoothingEvent,
};

use crate::parse_in_time;

fn read(dialect: Dialect, nc: &str) -> Result<ParsedProgram, GcodeError> {
    parse_in_time(nc, &ParseOptions { dialect, ..Default::default() })
}

fn ok(dialect: Dialect, nc: &str) -> ParsedProgram {
    match read(dialect, nc) {
        Ok(p) => p,
        Err(e) => panic!("refused {nc:?}: {e:?}"),
    }
}

/// The refusal text of `block` on line 2, which must name the line.
fn refusal(dialect: Dialect, block: &str) -> String {
    match read(dialect, &format!("G21 G90\n{block}\nM30\n")) {
        Err(GcodeError::UnsupportedCode { line: 2, code, reason }) => format!("{code}: {reason}"),
        other => panic!("{block}: {other:?}"),
    }
}

fn event(line: usize, block: &str, tolerance_mm: Option<f64>) -> SmoothingEvent {
    SmoothingEvent { line, block: block.to_owned(), tolerance_mm }
}

fn blend(line: usize, tolerance_mm: Option<f64>) -> PathToleranceEvent {
    PathToleranceEvent { line, mode: PathControlMode::Continuous { tolerance_mm } }
}

#[test]
fn a_haas_safe_start_line_with_g0_and_g80_reads() {
    for start in ["G0 G17 G40 G49 G80 G90", "G80 G90 G17 G40 G49 G0"] {
        let p = ok(Dialect::haas(), &format!("G21\n{start}\nX5. Y5. Z5.\nM30\n"));
        assert_eq!(p.sections[0].toolpath.moves.len(), 1, "{start}");
    }
    // A cycle still ends at G80, and the axis words of the block are a rapid.
    let p = ok(Dialect::haas(), "G21 G90 G0 X0 Y0 Z5.\nG81 X10. Y0 Z-3. R1. F100.\nG0 G80 Z25.\nX30.\n");
    assert_eq!(p.sections[0].toolpath.cycles.len(), 1);
    assert_eq!(p.final_modal.motion, MotionMode::Rapid);
}

#[test]
fn the_documented_group_1_controls_still_refuse_g0_beside_g80() {
    for d in [Dialect::rs274(), Dialect::linuxcnc(), Dialect::tormach()] {
        let e = read(d.clone(), "G21 G90\nG0 G80 X5.\n");
        assert!(matches!(e, Err(GcodeError::InvalidModal { line: 2, .. })), "{}: {e:?}", d.name);
    }
}

#[test]
fn g187_is_an_event_with_its_corner_rounding_and_moves_nothing() {
    let cut = "G0 X0 Y0 Z5.\nG1 Z-1. F100.\nX10.\n";
    let plain = ok(Dialect::haas(), &format!("G21 G90\n{cut}M30\n"));
    let p = ok(Dialect::haas(), &format!("G21 G90\nG187 P3 E0.01\n{cut}G187\nG187 P1\nM30\n"));
    assert_eq!(p.sections[0].toolpath, plain.sections[0].toolpath);
    assert_eq!(p.smoothing, vec![event(2, "G187 P3 E0.01", Some(0.01)), event(6, "G187", None), event(7, "G187 P1", None)]);
    // The path tolerance rule of the read-back reads the same statements.
    assert_eq!(p.path_tolerances, vec![blend(2, Some(0.01)), blend(6, None), blend(7, None)]);
}

#[test]
fn an_inch_g187_e_is_kept_in_mm_and_needs_a_stated_unit() {
    let p = ok(Dialect::haas(), "G20 G90\nG187 E0.001\nM30\n");
    let t = p.smoothing[0].tolerance_mm.expect("E states a value");
    assert!((t - 0.0254).abs() < 1e-12, "0.001 in = 0.0254 mm, got {t}");
    let e = read(Dialect::haas(), "G187 E0.001\n");
    assert!(matches!(e, Err(GcodeError::MissingUnitMode { line: 1 })), "{e:?}");
}

#[test]
fn g5_1_is_an_event_with_no_tolerance() {
    let p = ok(Dialect::fanuc(), "G21 G90\nG05.1 Q1 R5\nG0 X0 Y0 Z5.\nG5.1 Q0\nG5.1 Q1\nM30\n");
    assert_eq!(p.smoothing, vec![event(2, "G05.1 Q1 R5", None), event(4, "G5.1 Q0", None), event(5, "G5.1 Q1", None)]);
    assert_eq!(p.path_tolerances, vec![blend(2, None), blend(4, None), blend(5, None)]);
}

#[test]
fn exact_stop_stays_in_force_over_a_smoothing_word() {
    let p = ok(Dialect::haas(), "G21 G90\nG61\nG187 P1 E0.5\nM30\n");
    assert_eq!(p.final_modal.path_control, PathControlMode::ExactStop);
    assert_eq!(p.path_tolerances, vec![PathToleranceEvent { line: 2, mode: PathControlMode::ExactStop }]);
    assert_eq!(p.smoothing, vec![event(3, "G187 P1 E0.5", Some(0.5))]);
}

#[test]
fn a_form_that_is_not_known_is_refused_by_name_and_line() {
    for (block, says) in [
        ("G187 P9", "P1 (rough), P2 (medium) or P3 (finish)"),
        ("G187 P0", "P1 (rough), P2 (medium) or P3 (finish)"),
        ("G187 P1.5", "P1 (rough), P2 (medium) or P3 (finish)"),
        ("G187 E-0.1", "must be non-negative"),
        ("G187 P1 P2", "duplicate 'P'"),
        ("G187 Q1", "Q1 is not read beside"),
        ("G0 X5. G187 P1", "G0 is not read beside"),
        ("G187 G187", "G187 is not read beside"),
    ] {
        let e = refusal(Dialect::haas(), block);
        assert!(e.starts_with(&format!("{block}: ")) && e.contains(says), "{block}: {e}");
    }
    for (block, says) in [
        ("G5.1", "needs a Q word"),
        ("G5.1 Q2 X0 Y0 Z0", "X0 is not read beside"),
        ("G5.1 Q2", "only G5.1 Q1 and G5.1 Q0"),
        ("G5.1 Q0 R1", "only valid with G5.1 Q1"),
        ("G5.1 Q1 R0", "R1 to R10"),
        ("G5.1 Q1 R11", "R1 to R10"),
        ("G5.1 Q1 R1.5", "R1 to R10"),
        ("G5.1 Q1 P1", "P1 is not read beside"),
    ] {
        let e = refusal(Dialect::fanuc(), block);
        assert!(e.starts_with(&format!("{block}: ")) && e.contains(says), "{block}: {e}");
    }
    ok(Dialect::fanuc(), "G5.1 Q1 R10\n");
}

#[test]
fn a_control_without_the_word_refuses_it() {
    for (d, block) in [
        (Dialect::fanuc(), "G187 P1"),
        (Dialect::linuxcnc(), "G187 P1"),
        (Dialect::haas(), "G5.1 Q1"),
        (Dialect::rs274(), "G5.1 Q1"),
    ] {
        assert!(read(d.clone(), &format!("G21\n{block}\n")).is_err(), "{}: {block}", d.name);
    }
}

#[test]
fn a_smoothing_word_after_the_program_end_is_refused() {
    let e = read(Dialect::haas(), "G21\nM30\nG187\n");
    assert!(matches!(e, Err(GcodeError::Syntax { line: 3, .. })), "{e:?}");
}

#[test]
fn a_cycle_goes_on_after_a_smoothing_word() {
    let p = ok(Dialect::fanuc(), "G21 G90 G0 X0 Y0 Z5.\nG81 X10. Z-3. R1. F100.\nG5.1 Q0\nX20.\nG80\nM30\n");
    let at: Vec<f64> = p.sections[0].toolpath.cycles.iter().map(|c| c.xy.x).collect();
    assert_eq!(at, vec![10.0, 20.0]);
}

#[test]
fn a_block_number_is_no_part_of_the_smoothing_and_a_negative_zero_is_zero() {
    let p = ok(Dialect::haas(), "N10 G21 G90\nN20 G187 P3 E0.01\nN30 G187 E-0.0\nN40 M30\n");
    assert_eq!(p.smoothing[0], event(2, "G187 P3 E0.01", Some(0.01)));
    let zero = p.smoothing[1].tolerance_mm.expect("E states a value");
    assert!(zero == 0.0 && zero.is_sign_positive(), "{zero:?}");
}
