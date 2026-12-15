//! #4722: an NC program whose `G10 L2` changes the origin of the active
//! work offset after a move. The simulation maps each section where the
//! machine is: the second plunge of the probe is at the machine point of
//! the first, so it gouges the part on its own line. When the parser
//! does not know the origin before the G10, the program is refused by
//! name on the G10 line.
//!
//! Gate map: covers app::nc_sim.
//!
//! Provenance: our own probe program (review of the G10 L2 reader);
//! G10 L2 from RS-274/NGC (NISTIR 6556 §3.5.5) and the public FANUC
//! milling operator manual.

use camcraft_app::geometry::Point3;
use camcraft_app::nc_sim::{simulate_nc_text, NcFindingKind, NcSimError, NcSimOptions};

use super::{known_parse, known_opts, world};

/// Line 5 plunges into the part top (Z18) at X0 Y0. Line 7 moves the G54
/// origin +100 in X, line 8 is an incremental zero move, and line 9
/// plunges again at the same machine point.
const PROBE: &str =
    "G21 G17 G90 G54\nT1 M6\nS8000 M3\nG0 X0 Y0 Z30\nG1 Z15 F300\nG0 Z30\nG10 L2 P1 X100 Y0 Z0\nG91 G0 X0\nG90 G1 Z15\nG0 Z30\nM5\nM30";

fn gouge_lines(r: &camcraft_app::nc_sim::NcSimReport) -> Vec<usize> {
    let mut lines: Vec<usize> = r.findings.iter().filter(|f| f.kind == NcFindingKind::Gouge).map(|f| f.line).collect();
    lines.dedup();
    lines
}

#[test]
fn nc_g10_after_a_move_maps_the_next_moves_at_the_machine_point() {
    let world = world();
    let mut parse = known_parse();
    parse.references.wcs_origins[0] = Some(Point3::ZERO);
    let r = simulate_nc_text(&world, PROBE, &parse, &known_opts()).expect("simulates");
    let lines = gouge_lines(&r);
    assert!(lines.contains(&5), "the first plunge gouges: {:?}", r.findings);
    assert!(lines.contains(&9), "the second plunge is at the same machine point and gouges too: {:?}", r.findings);
}

#[test]
fn nc_g10_after_a_move_with_only_the_shared_default_origin_is_refused() {
    // `g53_origin` is one default for all offsets, not a known G54 origin.
    let world = world();
    let mut parse = known_parse();
    parse.references.g53_origin = Some(Point3::ZERO);
    match simulate_nc_text(&world, PROBE, &parse, &NcSimOptions { ..known_opts() }) {
        Err(NcSimError::Parse(e)) => assert!(e.contains("line 7") && e.contains("G10 L2 P1"), "{e}"),
        Err(e) => panic!("refused for a different reason: {e}"),
        Ok(r) => panic!("the G54 origin before line 7 is not known, but the program is judged: gouges on {:?}", gouge_lines(&r)),
    }
}
