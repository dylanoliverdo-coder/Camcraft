//! #4722: a program `G10 L2` that changes the origin of the active work
//! offset after a move. The check frames each section where the machine
//! is: with the old origin known (`--wcs`), the move after the G10 is
//! judged at its machine point; with the old origin not known, the
//! program is refused by name on the G10 line.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own probe programs (review of the G10 L2 reader);
//! G10 L2 from RS-274/NGC (NISTIR 6556 §3.5.5) and the public FANUC
//! milling operator manual.

use std::collections::BTreeMap;

use camcraft_gcode::Dialect;
use camcraft_simview::check::{frames, program};

use super::{check, program as nc_program, text, tmp, STOCK, TOOLS};

/// The probe: line 5 plunges, line 7 moves the G54 origin +100 in X,
/// line 8 is an incremental zero move, line 9 plunges again. The tool
/// does not move in X on the machine, so line 9 is at the machine
/// point of line 5.
const PROBE: &str = "G21 G17 G90\nT1 M6\nS1000 M3\nG54 G0 X0 Y0 Z10\nG1 Z-5 F100\nG0 Z10\nG10 L2 P1 X100 Y0 Z0\nG91 G0 X0\nG90 G1 Z-5\nM5\nM30\n";

/// The end of the move on NC `line` in the frame of the first section,
/// as the stock and fixture checks place it. `None`: not judged.
fn judged_end(p: &program::Program, line: usize) -> Option<[f64; 3]> {
    let base = p.sections.first().map(|s| (s.offset, s.origin))?;
    for s in &p.sections {
        if let Some(i) = s.lines.iter().position(|l| *l == line) {
            if s.skip.get(i).copied().unwrap_or(true) {
                return None;
            }
            let d = frames::shift(base, (s.offset, s.origin))?;
            let mv = frames::shifted(&s.moves[i], d);
            return Some([mv.to.x, mv.to.y, mv.to.z]);
        }
    }
    None
}

fn near(a: Option<[f64; 3]>, b: [f64; 3]) -> bool {
    a.is_some_and(|a| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9))
}

#[test]
fn a_g10_after_a_move_frames_the_next_moves_at_the_machine_point() {
    let wcs = BTreeMap::from([(1u8, [0.0, 0.0, 0.0])]);
    let p = program::read(PROBE, Dialect::fanuc(), &wcs, None).expect("the probe parses with --wcs G54=0,0,0");
    let origins: Vec<Option<[f64; 3]>> = p.sections.iter().filter(|s| !s.moves.is_empty()).map(|s| s.origin).collect();
    assert_eq!(origins, vec![Some([0.0; 3]), Some([100.0, 0.0, 0.0])], "each section has the origin that the machine used");
    assert!(near(judged_end(&p, 5), [0.0, 0.0, -5.0]), "line 5: {:?}", judged_end(&p, 5));
    assert!(near(judged_end(&p, 9), [0.0, 0.0, -5.0]), "line 9 is at the machine point of line 5: {:?}", judged_end(&p, 9));
}

#[test]
fn a_g10_after_a_move_with_no_wcs_is_refused_on_its_line() {
    match program::read(PROBE, Dialect::fanuc(), &BTreeMap::new(), None) {
        Err(e) => assert!(e.contains("line 7") && e.contains("G10 L2 P1"), "{e}"),
        Ok(p) => panic!("the G54 origin before line 7 is not known, but line 9 is judged at {:?}", judged_end(&p, 9)),
    }
}

/// After the slot (lines 8-11), line 13 moves the G54 origin +100 in X
/// and line 15 rapids down at machine X30, into the stock under the slot.
const AFTER_SLOT: &str = "G0 Z10.\nG10 L2 P1 X100. Y0 Z50.\nG91 G0 X0\nG90 G0 Z-5.\n";

#[test]
fn check_judges_a_rapid_after_a_g10_at_its_machine_point() {
    let nc = tmp("g10-known.nc", &nc_program(AFTER_SLOT));
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 15: the rapid runs T1 through material at X30.000"), "{out}");
}

#[test]
fn check_refuses_a_g10_after_a_move_when_the_old_origin_is_not_known() {
    let nc = tmp("g10-unknown.nc", &nc_program(AFTER_SLOT));
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(out.contains("line 13: G10 L2 P1 after motion in G54"), "{out}");
}
