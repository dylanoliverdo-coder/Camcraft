//! Path-control statements (#5763): each `G61` and `G64` of a program is kept as an event with its line, the `G64 P` tolerance in mm.
//! Provenance: LinuxCNC G-code reference, "G61 Exact Path Mode" and "G64 Path Blending"; RS-274/NGC (NISTIR 6556) modal group 13; programs made up, values by hand.

use camcraft_gcode::{Dialect, ParseOptions, PathControlMode, PathToleranceEvent};

use crate::parse_in_time;

fn linuxcnc() -> ParseOptions {
    ParseOptions { dialect: Dialect::linuxcnc(), ..Default::default() }
}

#[test]
fn g64_and_g61_are_kept_as_events_with_their_lines() {
    let nc = "G21 G90 G54\nG64 P0.025\nG0 X0 Y0 Z5\nG1 Z-1 F100\nG61\nG1 X10\nG64\nG1 Y10\nM30\n";
    let p = parse_in_time(nc, &linuxcnc()).expect("reads");
    assert_eq!(
        p.path_tolerances,
        vec![
            PathToleranceEvent { line: 2, mode: PathControlMode::Continuous { tolerance_mm: Some(0.025) } },
            PathToleranceEvent { line: 5, mode: PathControlMode::ExactStop },
            PathToleranceEvent { line: 7, mode: PathControlMode::Continuous { tolerance_mm: None } },
        ]
    );
}

#[test]
fn an_inch_g64_p_is_kept_in_mm() {
    let nc = "G20 G90 G54\nG64 P0.001\nG0 X0 Y0 Z0.2\nG1 Z-0.04 F4\nM30\n";
    let p = parse_in_time(nc, &linuxcnc()).expect("reads");
    let [PathToleranceEvent { line: 2, mode: PathControlMode::Continuous { tolerance_mm: Some(t) } }] = p.path_tolerances[..]
    else {
        panic!("{:?}", p.path_tolerances);
    };
    assert!((t - 0.0254).abs() < 1e-12, "0.001 in = 0.0254 mm, got {t}");
}

#[test]
fn a_program_with_no_path_control_word_has_no_event() {
    let p = parse_in_time("G21 G90\nG0 X0 Y0 Z5\nG1 Z-1 F100\nM30\n", &linuxcnc()).expect("reads");
    assert!(p.path_tolerances.is_empty());
}
