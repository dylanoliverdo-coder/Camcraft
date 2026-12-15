//! `G97` and `G92.1` in a safety line change no reader state; `G96`, `G92`, `G92.2` and `G92.3` stay refused by name (#5214).
//! Provenance: RS-274/NGC (NISTIR 6556, `G92.1`) and the LinuxCNC G-code reference (`G92.1`, `G96`, `G97`), behaviour only.

use camcraft_gcode::{Dialect, GcodeError, ParseOptions, ReferencePositions};
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

fn opts(dialect: Dialect) -> ParseOptions {
    ParseOptions {
        dialect,
        references: ReferencePositions::zero(),
        ..Default::default()
    }
}

fn all_dialects() -> Vec<Dialect> {
    vec![
        Dialect::rs274(),
        Dialect::fanuc(),
        Dialect::haas(),
        Dialect::tormach(),
        Dialect::linuxcnc(),
        Dialect::grblhal(),
        Dialect::tinyg(),
        Dialect::carvera(),
    ]
}

/// A short program whose line 1 takes the extra safety words.
fn program(extra: &str) -> String {
    format!("G21 G17 G90 G94{extra}\nS1000 M3\nG0 X10 Y10\nG1 Z-1 F100\nG0 Z10\nM5\nM30\n")
}

fn refusal_in(d: &Dialect, nc: &str) -> GcodeError {
    match parse_in_time(nc, &opts(d.clone())) {
        Ok(_) => panic!("{}: expected a refusal for {nc:?}", d.name),
        Err(e) => e,
    }
}

fn is_refusal_of(e: &GcodeError, want_line: usize, want_code: &str) -> bool {
    matches!(e, GcodeError::UnsupportedCode { line, code, .. } if *line == want_line && code == want_code)
}

#[test]
fn g97_is_read_in_supported_dialects_and_changes_no_state() {
    for d in [Dialect::fanuc(), Dialect::tormach(), Dialect::linuxcnc()] {
        let plain = parse_in_time(&program(""), &opts(d.clone())).unwrap_or_else(|e| panic!("{}: {e:?}", d.name));
        let with = parse_in_time(&program(" G97"), &opts(d.clone()))
            .unwrap_or_else(|e| panic!("{}: G97 (spindle speed in RPM) must read: {e:?}", d.name));
        assert_eq!(with, plain, "{}", d.name);
        assert_eq!(with.final_modal.spindle_rpm, Some(1000.0), "{}: S stays RPM", d.name);
        // `G97` with its `S` on one block, as a lathe-style line writes it.
        let p = parse_in_time("G21\nG97 S1200 M3\nM5\nM30\n", &opts(d.clone()))
            .unwrap_or_else(|e| panic!("{}: {e:?}", d.name));
        assert_eq!(p.final_modal.spindle_rpm, Some(1200.0), "{}", d.name);
    }
}

#[test]
fn g97_is_refused_in_dialects_without_rpm_mode_support() {
    for d in [
        Dialect::rs274(),
        Dialect::haas(),
        Dialect::grblhal(),
        Dialect::tinyg(),
        Dialect::carvera(),
    ] {
        let e = refusal_in(&d, &program(" G97"));
        assert!(is_refusal_of(&e, 1, "G97"), "{}: {e:?}", d.name);
    }
}

#[test]
fn g96_constant_surface_speed_is_refused_by_name() {
    for d in all_dialects() {
        let e = refusal_in(&d, &program(" G96"));
        assert!(is_refusal_of(&e, 1, "G96"), "{}: {e:?}", d.name);
        assert!(e.to_string().contains("constant surface speed"), "{}: {e}", d.name);
    }
}

#[test]
fn g92_1_is_read_where_it_resets_the_g92_offsets_and_changes_no_state() {
    for d in all_dialects() {
        let reads = !matches!(d.name.as_str(), "fanuc" | "haas");
        assert_eq!(d.g92_1_resets_offsets, reads, "{}", d.name);
        if reads {
            let plain = parse_in_time(&program(""), &opts(d.clone())).unwrap_or_else(|e| panic!("{}: {e:?}", d.name));
            let with = parse_in_time(&program(" G92.1"), &opts(d.clone()))
                .unwrap_or_else(|e| panic!("{}: G92.1 must read: {e:?}", d.name));
            assert_eq!(with, plain, "{}", d.name);
            // A reset on its own block leaves the following move intact.
            let alone = parse_in_time("G21\nG92.1\nG0 X1\nM30\n", &opts(d.clone()));
            assert!(alone.is_ok(), "{}: {alone:?}", d.name);
        } else {
            // FANUC `G92.1` presets the workpiece coordinate system: a different word.
            let e = refusal_in(&d, &program(" G92.1"));
            assert!(is_refusal_of(&e, 1, "G92.1"), "{}: {e:?}", d.name);
            assert!(e.to_string().contains("G92 offset"), "{}: {e}", d.name);
        }
    }
}

#[test]
fn g92_that_sets_or_restores_an_offset_is_still_refused_by_name() {
    for d in all_dialects() {
        for (block, code) in [
            ("G92 X0 Y0 Z0", "G92"),
            ("G92 X10", "G92"),
            ("G92", "G92"),
            ("G92.2", "G92.2"),
            ("G92.3", "G92.3"),
        ] {
            let e = refusal_in(&d, &format!("G21\nG0 X5 Y5 Z5\n{block}\nG0 X0\nM30\n"));
            assert!(is_refusal_of(&e, 3, code), "{} {block}: {e:?}", d.name);
            assert!(e.to_string().contains("G92 offset"), "{} {block}: {e}", d.name);
        }
    }
}

#[test]
fn carvera_reset_ignores_axis_words_without_moving() {
    let nc = "G21 G90\nG0 X20 Y5 Z3\nG92.1 X0 Y0 Z0\nG1 X30 F100\nM30\n";
    let p = parse_in_time(nc, &opts(Dialect::carvera())).expect("Carvera reset must read");
    let section = &p.sections[0];
    assert_eq!(section.move_lines, [2, 4]);
    assert_eq!(p.line_map.moves_on_line(3).count(), 0);
    assert_eq!(section.toolpath.moves[1].from, Point3::new(20.0, 5.0, 3.0));
    assert_eq!(section.toolpath.moves[1].to, Point3::new(30.0, 5.0, 3.0));
}

#[test]
fn carvera_refuses_reset_with_explicit_motion_in_either_order() {
    let d = Dialect::carvera();
    for block in ["G92.1 G1 X0", "G1 G92.1 X0"] {
        let e = refusal_in(&d, &format!("G21 G90 F100\nG0 X20\n{block}\nM30\n"));
        assert!(
            matches!(&e, GcodeError::InvalidModal { line: 3, message }
                if message.contains("G92.1") && message.contains("explicit motion")),
            "{block}: {e:?}"
        );
    }
}

#[test]
fn linuxcnc_reset_leaves_axis_words_for_active_motion() {
    let nc = "G21 G90\nG0 X20\nG92.1 X0\nG1 X30 F100\nM30\n";
    let p = parse_in_time(nc, &opts(Dialect::linuxcnc())).expect("LinuxCNC reset must read");
    let section = &p.sections[0];
    assert_eq!(section.move_lines, [2, 3, 4]);
    assert_eq!(section.toolpath.moves[2].from, Point3::ZERO);
}

#[test]
fn linuxcnc_reset_conflicts_with_other_group_zero_words_in_either_order() {
    let d = Dialect::linuxcnc();
    for block in [
        "G92.1 G92.1",
        "G92.1 G4 P1",
        "G4 G92.1 P1",
        "G92.1 G10 L2 P1 X5",
        "G10 G92.1 L2 P1 X5",
        "G92.1 G28",
        "G28 G92.1",
        "G92.1 G30",
        "G30 G92.1",
        "G92.1 G53 G0 X5",
        "G53 G92.1 G0 X5",
    ] {
        let e = refusal_in(&d, &format!("G21 G90\nG0 X20\n{block}\nM30\n"));
        assert!(
            matches!(&e, GcodeError::InvalidModal { line: 3, message }
                if message.contains("Group 0")),
            "{block}: {e:?}"
        );
    }
}

#[test]
fn linuxcnc_rejects_multiple_spindle_mode_words_in_either_order() {
    let d = Dialect::linuxcnc();
    for block in ["G97 G97", "G96 G97", "G97 G96"] {
        let e = refusal_in(&d, &program(&format!(" {block}")));
        assert!(
            matches!(&e, GcodeError::InvalidModal { line: 1, message }
                if message.contains("spindle speed mode")),
            "{block}: {e:?}"
        );
    }
}
