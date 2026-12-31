//! #9517: on a generated machine model, the machine model check names each
//! part that has no body as not judged, and it passes only when each part
//! has a body. Before, it judged the bodies that were left and said that
//! "the spindle side clears the work side", with no spindle or no table in
//! the model.
//!
//! Gate map: covers camcraft-simview src/check/model.rs.
//!
//! Provenance: `vmc-tree.mch` with one fact removed and the shipped
//! `haas-vf2-hrt210.mch`; our own program and assertions.

use std::path::Path;

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

const PASS: &str = "PASS        machine model: 5 moves: the spindle side clears the work side (judged on a generated model)";
const NO_SPINDLE: &str = "NOT JUDGED  machine model: <mch>: part head has no spindle body: the spindle is not judged against the work side";
/// The spindle sizes of the head of `vmc-tree.mch`.
const SPINDLE_SIZE: &str = r#", "body_diameter": 100.0, "body_length": 150.0"#;

/// `vmc-tree.mch` without `fact`, as a machine file named `name`.
fn without(name: &str, fact: &str) -> String {
    let mch = std::fs::read_to_string(tree_mch()).expect("the fixture reads");
    assert_eq!(mch.matches(fact).count(), 1, "the fact of the fixture: {fact}");
    tmp(name, &mch.replace(fact, ""))
}

/// The slot program on the machine file `mch` with the work offset `wcs`:
/// the exit code, the report, and the lines of the machine model check with
/// the name of the file as `<mch>`.
fn run(mch: &str, wcs: &str) -> (Option<i32>, String, Vec<String>) {
    let name = Path::new(mch).file_name().and_then(|n| n.to_str()).expect("a file name").to_owned();
    let (nc, post) = (tmp(&format!("{name}.nc"), &program("")), at("assets/posts/fanuc.cps"));
    let o = check(&[&nc, "--post", &post, "--machine", mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", wcs, "--start", "-30,0,100"]);
    let out = text(&o);
    // The label of a line is 12 characters. A note of the model judges nothing.
    let of_check = |l: &&str| !l.starts_with("note") && l.get(12..).is_some_and(|rest| rest.starts_with("machine model: "));
    let lines = out.lines().filter(of_check).map(|l| l.replace(&format!("{name}: "), "<mch>: ")).collect();
    (o.status.code(), out, lines)
}

#[test]
fn a_head_with_no_spindle_size_is_named_and_the_check_does_not_pass() {
    let mch = without("bodies-no-spindle.mch", SPINDLE_SIZE);
    let (code, out, lines) = run(&mch, "G54=0,0,50");
    assert_eq!(lines, [NO_SPINDLE], "{out}");
    assert_eq!(code, Some(3), "{out}");
    // The note of the model says which number the file does not state.
    assert!(out.contains("note        machine model: part head: no spindle diameter and no spindle length is stated"), "{out}");
}

#[test]
fn a_slide_with_no_travel_and_the_table_that_it_sizes_are_named() {
    let mch = without("bodies-no-x.mch", r#" "travel": { "min": -300.0, "max": 300.0 },"#);
    let (code, out, lines) = run(&mch, "G54=0,0,50");
    let want = [
        "NOT JUDGED  machine model: <mch>: part base has no body: the spindle side is not judged against it",
        "NOT JUDGED  machine model: <mch>: part x has no body: the spindle side is not judged against it",
    ];
    assert_eq!(lines, want, "{out}");
    assert_eq!(code, Some(3), "{out}");
}

#[test]
fn a_model_with_a_body_on_each_part_passes() {
    let (_, out, lines) = run(&tree_mch(), "G54=0,0,50");
    assert_eq!(lines, [PASS], "{out}");
    // The tool envelope is the room of a tool, not steel: the check does not
    // judge it, so a model without it passes also.
    let station = r#",
            "tool_station": { "max_tool_length": 100.0, "max_tool_diameter": 20.0 }"#;
    let (_, out, lines) = run(&without("bodies-no-station.mch", station), "G54=0,0,50");
    assert_eq!(lines, [PASS], "{out}");
    assert!(out.contains("no body is generated for the tool envelope"), "{out}");
}

#[test]
fn a_hit_between_two_bodies_that_the_model_has_fails_as_before() {
    // The nose at work Z0 is 150 mm under the top of the table: the Z slide
    // starts in the bodies of the work side.
    let mch = without("bodies-no-spindle-low.mch", SPINDLE_SIZE);
    let (code, out, lines) = run(&mch, "G54=0,0,-220");
    assert_eq!(code, Some(2), "{out}");
    // The five FAIL lines are those of the check before #9517, to the letter.
    let hit = |line: u8, at: &str| format!("FAIL        machine model: line {line}: the slide body of part z meets part x at machine {at} (judged on a generated model)");
    let want = [
        NO_SPINDLE.to_owned(),
        hit(8, "X-30.000 Y0.000 Z-100.010"),
        hit(9, "X-30.000 Y0.000 Z-140.000"),
        hit(10, "X-30.000 Y0.000 Z-148.000"),
        hit(11, "X-30.000 Y0.000 Z-152.000"),
        hit(12, "X30.000 Y0.000 Z-152.000"),
    ];
    assert_eq!(lines, want, "{out}");
}

#[test]
fn a_rotary_part_has_no_body_and_is_named() {
    // A rotary part states an angle and no length, so the generated model
    // never has its body. This shipped file states no spindle size either.
    let (code, out, lines) = run(&at("assets/machines/haas-vf2-hrt210.mch"), "G54=0,0,200");
    let want = ["NOT JUDGED  machine model: <mch>: part hrt210 has no body: the spindle side is not judged against it", NO_SPINDLE];
    assert_eq!(lines, want, "{out}");
    assert_eq!(code, Some(3), "{out}");
}
