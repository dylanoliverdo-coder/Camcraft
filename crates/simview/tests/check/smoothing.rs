//! #9044: `camcraft-sim check` names each corner smoothing block (`G187`, `G5.1`) by line,
//! and the word does not change what the checks decide.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures.

use super::{check, program, text, tmp, STOCK, TOOLS};

fn run(name: &str, dialect: &str, extra: &str) -> (Option<i32>, String) {
    let nc = tmp(name, &program(extra));
    let o = check(&[nc.as_str(), "--dialect", dialect, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100"]);
    (o.status.code(), text(&o))
}

/// The lines of the report that speak of the smoothing.
fn notes(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.contains("corner smoothing")).collect()
}

#[test]
fn check_names_the_smoothing_blocks_by_line_and_judges_the_rest() {
    let (plain_code, plain) = run("smooth-none.nc", "haas", "");
    assert!(notes(&plain).is_empty(), "{plain}");
    let (code, out) = run("smooth-haas.nc", "haas", "G187 P3 E0.01\nG187\n");
    assert_eq!(code, plain_code, "the smoothing words change no verdict:\n{out}");
    assert!(out.contains("PASS        stock: "), "{out}");
    let n = notes(&out);
    assert_eq!(n.len(), 1, "{out}");
    assert!(n[0].contains("line 12 G187 P3 E0.01, line 13 G187") && !n[0].contains("more"), "{out}");

    let (code, out) = run("smooth-fanuc.nc", "fanuc", "G05.1 Q1 R5\n");
    assert_eq!(code, plain_code, "{out}");
    assert!(notes(&out).iter().any(|l| l.contains("line 12 G05.1 Q1 R5")), "{out}");
}

#[test]
fn a_long_list_is_cut_and_says_how_many_are_left() {
    let (_, out) = run("smooth-ten.nc", "haas", &"G187 P1\n".repeat(10));
    assert!(out.contains("line 21 G187 P1") && !notes(&out)[0].contains("more"), "{out}");
    let (_, out) = run("smooth-many.nc", "haas", &"G187 P1\n".repeat(13));
    assert!(out.contains("line 21 G187 P1 and 3 more") && !out.contains("line 22 G187"), "{out}");
}
