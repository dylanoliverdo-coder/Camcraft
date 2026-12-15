//! #5091: `camcraft-sim check --indexed-a +X|-X` states the machine's indexed A axis (about X,
//! through the work offset's Y0 Z0). The moves cut at an A index other than 0 are judged on
//! the stock in the part frame (#5120) and named as not judged for the fixtures and the machine
//! model; the moves at A0 are judged as before.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures; RS-274 / ISO 841 for the A axis.

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The slot program, then a retract, an index to A90, two rapids at A90 (lines 14-15), and A0.
/// The rapid to X0 Y-5 Z5 is clear of the stock in the machine frame, but in the part frame
/// (turned +90 about X) it ends at (0, -5, -5), inside the stock: judged as a 3-axis move it
/// would pass; judged in the part frame (#5120) it fails.
fn run(name: &str, flags: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, &program("G0 Z50.\nG0 A90.\nG0 X0 Y-5. Z5.\nG0 Z50.\nG0 A0.\n"));
    let mut args = vec![nc.as_str(), "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    args.extend_from_slice(flags);
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn check_names_the_indexed_moves_and_judges_them_on_the_turned_stock() {
    // #5120: the indexed rapid is judged on the turned stock, and runs through material. (A
    // reversed A, -X, turns the part -90 about X: the rapid ends over the stock at (0, 5, 5),
    // and the side of the tool, along +Y, passes about 1.5 mm into the corner of the stock top.)
    for sense in ["+X", "-X", "X"] {
        let (code, out) = run(&format!("index-{sense}.nc"), &["--indexed-a", sense]);
        assert_eq!(code, Some(2), "--indexed-a {sense}:\n{out}");
        assert!(out.contains("indexed A") && out.contains("A90") && out.contains("lines 14-15"), "--indexed-a {sense}:\n{out}");
        assert!(out.contains("FAIL        stock: line 14: the rapid runs T1 through material"), "--indexed-a {sense}:\n{out}");
        assert!(!(8..=12).any(|l| out.contains(&format!(": line {l}:"))), "the A0 slot is clean (--indexed-a {sense}):\n{out}");
    }
}

#[test]
fn check_refuses_an_a_word_without_the_flag_and_names_the_flag() {
    let (code, out) = run("index-none.nc", &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("line 13") && out.contains("--indexed-a"), "{out}");
}

#[test]
fn check_refuses_an_indexed_a_value_that_is_not_x() {
    for bad in ["", "Y", "+Y", "x2", "1,0,0"] {
        let (code, out) = run("index-bad.nc", &["--indexed-a", bad]);
        assert_eq!(code, Some(1), "--indexed-a {bad:?}:\n{out}");
        assert!(out.contains("--indexed-a") && !out.contains("unknown option"), "--indexed-a {bad:?}:\n{out}");
    }
}

#[test]
fn check_help_names_the_indexed_a_flag() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("--indexed-a"), "{out}");
}

/// The review of #5094: the turn of the part is never judged, so each A
/// turn is named by its line, also when no move follows at its index, and
/// a program with a turn can never exit 0. `retracted`: the tool is at Z50
/// for the turns; otherwise it is still in the slot at Z-2.
fn turns(name: &str, retracted: bool) -> (Option<i32>, String) {
    let extra = if retracted { "G0 Z50.\nG0 A90.\nG0 A0.\n" } else { "G0 A90.\nG0 A0.\n" };
    let nc = tmp(name, &program(extra));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let o = check(&[
        &nc, "--post", &post, "--machine", &mch, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50",
        "--start", "-30,0,100", "--indexed-a", "+X",
    ]);
    (o.status.code(), text(&o))
}

#[test]
fn check_names_each_a_turn_by_line_even_with_no_move_at_its_index() {
    for (name, retracted, first) in [("turn-up.nc", true, 13), ("turn-in-slot.nc", false, 12)] {
        let (code, out) = turns(name, retracted);
        assert_ne!(code, Some(0), "{name}: a turn is never judged:\n{out}");
        assert!(out.contains("NOT JUDGED") && out.contains("indexed A"), "{name}:\n{out}");
        assert!(out.contains(&format!("line {first}: A0 to A90")), "{name}:\n{out}");
        assert!(out.contains(&format!("line {}: A90 to A0", first + 1)), "{name}:\n{out}");
        assert!(out.contains("the turn of the part is not judged"), "{name}:\n{out}");
        assert!(!out.contains("result: ok"), "{name}:\n{out}");
    }
}
