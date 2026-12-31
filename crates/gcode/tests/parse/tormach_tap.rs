//! The Tormach dialect reads `P` on `G84` as the bottom dwell, so CamCraft reads back its own Tormach tap output (#5183).
//! Provenance: LinuxCNC G-code reference (`G84`, `P` dwell in seconds) and Tormach "PathPilot Post Processor Guidelines" (behaviour only).

use camcraft_gcode::{Dialect, GcodeError, ParseOptions, ReferencePositions};

use crate::parse_in_time;

/// The posted golden of `tormach.cps` for a tap with a 2 s dwell, then a tap with none.
const TORMACH_TAP_DWELL: &str = include_str!("../../../post/tests/golden/tap_dwell/tormach.nc");

fn opts(dialect: Dialect) -> ParseOptions {
    ParseOptions {
        dialect,
        ..Default::default()
    }
}

#[test]
fn tormach_tap_dwell_golden_reads_back_with_the_tormach_dialect() {
    // The golden moves with G53 and G30: the machine states those positions.
    let options = ParseOptions {
        references: ReferencePositions::zero(),
        ..opts(Dialect::tormach())
    };
    let p = parse_in_time(TORMACH_TAP_DWELL, &options)
        .unwrap_or_else(|e| panic!("own Tormach tap output must read back: {e:?}"));
    let dwells: Vec<f64> = p
        .sections
        .iter()
        .flat_map(|s| s.toolpath.cycles.iter().map(|c| c.dwell))
        .collect();
    assert_eq!(
        dwells,
        vec![2.0, 0.0],
        "G84 P2 is a 2 s dwell; the G84 after G80 has none"
    );
}

#[test]
fn tormach_g84_dwell_is_seconds_and_sticky_while_the_cycle_is_open() {
    let nc = "G21 G90 G17\nS1000 M3\nG0 X0 Y0 Z10.\nG99 G84 X0 Y0 Z-5. R2. P0.5 F1000\nX10.\nG80\n";
    let p = parse_in_time(nc, &opts(Dialect::tormach())).expect(nc);
    let dwells: Vec<f64> = p.sections[0]
        .toolpath
        .cycles
        .iter()
        .map(|c| c.dwell)
        .collect();
    assert_eq!(dwells, vec![0.5, 0.5]);
}

#[test]
fn other_dialects_still_refuse_p_on_g84() {
    let nc = "G21 G90 G17\nS1000 M3\nG0 X0 Y0 Z10.\nG84 X0 Y0 Z-5. R2. P2 F1000\nG80\n";
    for d in [
        Dialect::rs274(),
        Dialect::haas(),
        Dialect::grblhal(),
        Dialect::tinyg(),
        Dialect::carvera(),
    ] {
        let name = d.name.clone();
        assert!(!d.tap_dwell, "{name}");
        let e = parse_in_time(nc, &opts(d)).expect_err(&name);
        assert!(
            matches!(e, GcodeError::InvalidCycle { line: 4, .. }),
            "{name}: {e:?}"
        );
    }
}
