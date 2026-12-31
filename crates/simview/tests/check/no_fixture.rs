//! #9516: with no `--fixture` the fixture law of `camcraft-sim check` is not
//! judged, and the exit code is 3. `--no-fixture` states that nothing but
//! the stock stands in the work area: the law then passes on that word,
//! and its line names the word.
//!
//! Gate map: covers camcraft-simview src/check and src/viewer.rs.
//!
//! Provenance: our own fixtures.

use std::process::Command;

use camcraft_simview::check::args::Args;
use camcraft_simview::check::report::Kind;
use camcraft_simview::viewer::load;

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The slot program with `extra` after the slot, and each input of a run
/// that can exit 0 but the word on the fixtures: `more` has it.
fn run(name: &str, extra: &str, more: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, &program(extra));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let mut args = vec![nc.as_str(), "--post", post.as_str(), "--machine", mch.as_str(), "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    args.extend_from_slice(more);
    let o = check(&args);
    (o.status.code(), text(&o))
}

/// The line of a run that states no fixture and no clear work area.
const UNSTATED: &str = "NOT JUDGED  fixture law: no fixture is stated, so nothing says that the work area is clear";
/// The line of a run that states a clear work area.
const CLEAR: &str = "PASS        fixture law: no fixture is judged: --no-fixture states that nothing but the stock stands in the work area";
/// After the slot (line 12 on): the tool goes 30 mm past the side of the
/// stock and down to Z-80, 70 mm under the bottom face of the stock.
const UNDER: &str = "G0 Z10.\nG0 X70.\nG0 Z-80.\n";
/// A box under the stock, where a vise or a table is.
const BELOW: &str = "-100,-60,-60,100,60,-10";

#[test]
fn check_does_not_judge_the_fixture_law_when_no_fixture_is_stated() {
    let (code, out) = run("fixture-unstated.nc", "", &[]);
    assert_eq!(code, Some(3), "{out}");
    let line = out.lines().find(|l| l.starts_with(UNSTATED)).unwrap_or_else(|| panic!("the law is not named as not judged:\n{out}"));
    // The line names the two words that state the work area.
    assert!(line.contains("--fixture <box>") && line.contains("--no-fixture"), "{line}");
    assert!(!out.contains("PASS        fixture law"), "{out}");
    // It is the one check that did not run: each other check passes.
    assert_eq!(out.lines().filter(|l| l.starts_with("NOT JUDGED")).count(), 1, "{out}");
    assert!(!out.contains("FAIL") && !out.contains("result: ok"), "{out}");
}

#[test]
fn check_passes_the_fixture_law_on_the_word_that_the_work_area_is_clear() {
    let (code, out) = run("fixture-clear.nc", "", &["--no-fixture"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains(CLEAR), "{out}");
    assert!(!out.contains("NOT JUDGED") && !out.contains("FAIL"), "{out}");
    assert!(out.contains("result: ok (each check ran and passed)"), "{out}");
}

#[test]
fn a_tool_far_under_the_stock_does_not_exit_0_when_no_fixture_is_stated() {
    let (code, out) = run("fixture-under.nc", UNDER, &[]);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains(UNSTATED) && !out.contains("FAIL"), "{out}");
    // With a box where the vise or the table is, the same program fails on it.
    let (code, out) = run("fixture-under-box.nc", UNDER, &["--fixture", BELOW]);
    assert_eq!(code, Some(2), "{out}");
    let struck = |l: &str| l.starts_with("FAIL        fixture law: line 14: the ") && l.ends_with(" of T1 strikes a fixture box");
    assert!(out.lines().any(struck), "{out}");
    assert!(!(8..=13).any(|l| out.contains(&format!("fixture law: line {l}:"))), "the slot and the way to X70 are clear of the box:\n{out}");
    // The word is the caller's: with it the law has nothing to judge.
    let (code, out) = run("fixture-under-clear.nc", UNDER, &["--no-fixture"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains(CLEAR), "{out}");
}

#[test]
fn a_fixture_box_is_judged_as_before() {
    // A box that no move comes near: the law runs and passes on its moves.
    let (code, out) = run("fixture-far.nc", "", &["--fixture", BELOW]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("PASS        fixture law: 5 moves clear of 1 fixture boxes"), "{out}");
}

#[test]
fn check_refuses_the_two_words_that_say_opposite_things() {
    for more in [&["--no-fixture", "--fixture", BELOW][..], &["--fixture", BELOW, "--no-fixture"]] {
        let (code, out) = run("fixture-both.nc", "", more);
        assert_eq!(code, Some(1), "{more:?}:\n{out}");
        assert!(out.contains("camcraft-sim: --no-fixture says that nothing stands in the work area, and --fixture states a box there"), "{more:?}:\n{out}");
        assert!(!out.contains("fixture law"), "no check runs on such input:\n{out}");
    }
}

#[test]
fn check_help_names_the_word_and_what_exit_0_needs() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("[--fixture <box>]... [--no-fixture]"), "{out}");
    assert!(out.contains("    --no-fixture  nothing but the stock stands in the work area"), "{out}");
    assert!(out.contains("--no-fixture and --indexed-a are refused with it"), "the words that --job refuses:\n{out}");
    assert!(out.contains("    0  each check ran and passed (this needs --start and, with no --job, --fixture or --no-fixture)"), "{out}");
    // The help of the program has the word in the same two places.
    let o = Command::new(env!("CARGO_BIN_EXE_camcraft-sim")).arg("--help").output().expect("spawn");
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("[--fixture <box>]... [--no-fixture]"), "{out}");
    assert!(out.contains("(check: this needs --start and, with no --job, --fixture or\n       --no-fixture)"), "{out}");
}

#[test]
fn the_model_of_the_window_has_the_same_result() {
    let stated = Args { start: Some([-30.0, 0.0, 100.0]), ..super::viewer::args(&tmp("fixture-model.nc", &program("")), TOOLS) };
    assert!(stated.no_fixture, "the arguments of the window tests state the word");
    let model = load(&stated).expect("the inputs are good");
    assert_eq!((model.exit_code(), model.verdict()), (0, "result: ok (each check ran and passed)"));
    let model = load(&Args { no_fixture: false, ..stated }).expect("the inputs are good");
    assert_eq!((model.exit_code(), model.fail_count(), model.not_judged_count()), (3, 0, 1));
    let unjudged: Vec<_> = model.findings().iter().filter(|f| f.kind == Kind::NotJudged).map(|f| f.check.as_deref()).collect();
    assert_eq!(unjudged, [Some("fixture law")]);
}
