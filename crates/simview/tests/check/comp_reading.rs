//! #4784: `camcraft-sim check --comp radius|wear` states what the D register of a G41/G42
//! program holds. Under the radius reading the stock is cut as by the same contour written as
//! the cutter-centre path; the wear reading cuts the programmed path; with no `--comp` the
//! program is refused with a message that names the flag.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures; G40/G41 and the D register of RS-274/NGC (NISTIR 6556
//! §3.5.16). T1 (10 mm, r = 5) cuts 2 mm deep along Y0 from X-25 to X25 with G41 (left of a +X
//! move: the centre on Y5, worked by hand). Then T2 (2 mm) rapids at Z-1 along Y5: in the slot
//! of the radius reading (Y0..10) that is air; in the slot of the wear reading (Y-5..5) the
//! rapid runs through material.

use super::{check, text, tmp};

const STOCK: &str = "-40,-20,-10,40,20,0";
const TOOLS: &str = "T1=10:flute=20:holder=40x50,T2=2:flute=10:holder=40x50";

fn program(contour: &str) -> String {
    format!(
        "%\nO0100 (COMP)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-30. Y-10. Z10.\nG0 Z2.\nG1 Z-2. F300.\n{contour}G0 Z10.\nT2 M6\nG43 H2\nG0 X-20. Y5. Z10.\nG0 Z-1.\nG0 X20.\nG0 Z10.\nM5\nM30\n%\n"
    )
}

const COMPENSATED: &str = "G1 G41 D1 X-25. Y0. F600.\nG1 X25.\nG40 G1 X25. Y-10.\n";

fn run(name: &str, contour: &str, flags: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, &program(contour));
    let mut args = vec![nc.as_str(), "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,-10,100"];
    args.extend_from_slice(flags);
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn check_refuses_g41_without_comp_and_names_the_flag() {
    let (code, out) = run("comp-none.nc", COMPENSATED, &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("the D1 register is unset") && out.contains("--comp radius or --comp wear"), "{out}");
}

#[test]
fn check_cuts_g41_under_the_radius_reading_as_its_centre_path() {
    let (code, out) = run("comp-radius.nc", COMPENSATED, &["--comp", "radius"]);
    assert_eq!(code, Some(3), "only the post is not judged:\n{out}");
    assert!(out.contains("PASS        stock: "), "{out}");
    let centre = "G1 X-25. Y5. F600.\nG1 X25.\nG1 X25. Y-10.\n";
    let (code, plain) = run("comp-centre.nc", centre, &[]);
    assert_eq!(code, Some(3), "{plain}");
    assert!(plain.contains("PASS        stock: "), "{plain}");
}

#[test]
fn check_cuts_g41_under_the_wear_reading_on_the_programmed_path() {
    let (code, out) = run("comp-wear.nc", COMPENSATED, &["--comp", "wear"]);
    assert_eq!(code, Some(2), "the wrong reading shows on the stock:\n{out}");
    assert!(out.contains("the rapid runs T2 through material"), "{out}");
    let programmed = "G1 X-25. Y0. F600.\nG1 X25.\nG1 X25. Y-10.\n";
    let (code, plain) = run("comp-programmed.nc", programmed, &[]);
    assert_eq!(code, Some(2), "{plain}");
    assert!(plain.contains("the rapid runs T2 through material"), "{plain}");
}

#[test]
fn check_refuses_a_bad_or_repeated_comp_value() {
    for flags in [&["--comp", "control"][..], &["--comp", "radius", "--comp", "wear"]] {
        let (code, out) = run("comp-bad.nc", COMPENSATED, flags);
        assert_eq!(code, Some(1), "{flags:?}:\n{out}");
        assert!(out.contains("--comp") && !out.contains("unknown option"), "{flags:?}:\n{out}");
    }
}

#[test]
fn check_help_names_the_comp_flag() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("--comp radius|wear"), "{out}");
}
