//! #4723: `camcraft-sim check --passive-m <M codes>` lists the machine M
//! codes that move no axis. A listed code is kept and moves nothing; a
//! code that is not listed is refused with a message that names the flag;
//! a code that the parser reads itself is refused by name.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures; the M-word rules of RS-274/NGC (NISTIR
//! 6556) and ISO 6983.

use super::{check, program, text, tmp, STOCK, TOOLS};

/// The slot program with a clamp code `M10` after the slot (line 12).
fn run(name: &str, flags: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, &program("M10\n"));
    let mut args = vec![nc.as_str(), "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    args.extend_from_slice(flags);
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn check_reads_a_listed_passive_m_code() {
    for list in ["10", "M10", "10,11"] {
        let (code, out) = run(&format!("passive-{list}.nc"), &["--passive-m", list]);
        assert_eq!(code, Some(3), "--passive-m {list}: only the post is not judged:\n{out}");
        assert!(out.contains("PASS        stock: "), "--passive-m {list}:\n{out}");
    }
}

#[test]
fn check_refuses_an_unlisted_m_code_and_names_the_flag() {
    let (code, out) = run("passive-none.nc", &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("line 12") && out.contains("M10") && out.contains("--passive-m"), "{out}");
}

#[test]
fn check_refuses_a_passive_m_code_that_the_parser_reads() {
    let (code, out) = run("passive-m3.nc", &["--passive-m", "10,3"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("M3 (spindle clockwise) is read by the parser"), "{out}");
}

#[test]
fn check_refuses_a_passive_m_value_that_is_not_an_m_code() {
    for bad in ["", "M", "10.5", "-1", "70000", "G10"] {
        let (code, out) = run("passive-bad.nc", &["--passive-m", bad]);
        assert_eq!(code, Some(1), "--passive-m {bad:?}:\n{out}");
        assert!(out.contains("--passive-m") && !out.contains("unknown option"), "--passive-m {bad:?}:\n{out}");
    }
}

#[test]
fn check_help_names_the_passive_m_flag() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("--passive-m"), "{out}");
}
