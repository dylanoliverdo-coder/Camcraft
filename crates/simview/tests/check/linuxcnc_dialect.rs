//! A LinuxCNC post reads with the LinuxCNC dialect, which accepts the tap
//! dwell `P` on `G84`; `rs274` stays the strict RS-274/NGC reader (#5195).
//! Provenance: LinuxCNC G-code reference (`G84`, `P` dwell in seconds),
//! behaviour only.
//! Gate map: covers camcraft_simview::check::inputs.

use camcraft_gcode::Dialect;
use camcraft_simview::check::inputs::{dialect_named, DIALECTS};

#[test]
fn the_linuxcnc_name_reads_with_the_linuxcnc_dialect() {
    assert_eq!(dialect_named("linuxcnc"), Some(Dialect::linuxcnc()));
    assert_eq!(dialect_named("LinuxCNC"), Some(Dialect::linuxcnc()));
    assert!(DIALECTS.contains(&"linuxcnc"));
}

#[test]
fn the_other_dialect_names_keep_their_profiles() {
    for (name, want) in [
        ("rs274", Dialect::rs274()),
        ("fanuc", Dialect::fanuc()),
        ("haas", Dialect::haas()),
        ("tormach", Dialect::tormach()),
        ("grblhal", Dialect::grblhal()),
        ("tinyg", Dialect::tinyg()),
        ("carvera", Dialect::carvera()),
    ] {
        assert_eq!(dialect_named(name), Some(want), "{name}");
    }
    assert!(!dialect_named("rs274").is_some_and(|d| d.tap_dwell));
}
