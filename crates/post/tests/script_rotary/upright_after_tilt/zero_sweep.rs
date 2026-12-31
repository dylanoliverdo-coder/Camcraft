//! #6732: the return of the rotaries to zero (after a tilt and at the
//! program end) is one rapid from the held word to 0. Its whole sweep must
//! lie inside the travel that the machine file states for that rotary; a
//! sweep that leaves it is refused by name and not written.
//!
//! The largest return these posts can write: the held A and B words come
//! from the pose law (`cl::pose`, A in (-90, 90), B in (-180, 180]), so the
//! return of a tilt head turns at most 180 degrees, and never past a
//! stated travel.
//!
//! Provenance: RS-274 modal rotary words; our own design notes only.

use super::{dump_of, p, word, Move, MoveKind, Toolpath};
use camcraft_post::post::{cnc, engine};
use serde_json::{json, Value};

/// A section leaned `deg` about Y from its first move to its last: no
/// upright word, so the return to zero is the only word at B0.
fn leaned_path(deg: f64) -> Toolpath {
    let (s, c) = deg.to_radians().sin_cos();
    let lean = [s, 0.0, c];
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p(0.0, 0.0, 50.0), p(0.0, 0.0, 20.0), None).with_axis(lean),
        Move::new(MoveKind::Rapid, p(0.0, 0.0, 20.0), p(0.0, 0.0, 5.0), None).with_axis(lean),
        Move::new(MoveKind::Feed, p(0.0, 0.0, 5.0), p(0.0, 0.0, 0.0), Some(300.0)).with_axis(lean),
        Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), Some(500.0)).with_axis(lean),
        Move::new(MoveKind::Rapid, p(10.0, 0.0, 0.0), p(10.0, 0.0, 20.0), None).with_axis(lean),
    ])
}

/// The tilt head with the travel of rotary `letter` set to `lo..hi`.
fn tilthead_with(letter: &str, lo: f64, hi: f64) -> Value {
    let mut m = super::tilthead();
    let rs = m["kinematics"]["static"]["rotaries"].as_array_mut().unwrap_or_else(|| panic!("the tilt head states its rotaries"));
    let r = rs.iter_mut().find(|r| r["letter"] == letter).unwrap_or_else(|| panic!("no rotary {letter}"));
    r["travel"] = json!([lo, hi]);
    m
}

fn post_on(stem: &str, mch: &Value, r: &[cnc::Record]) -> engine::PostOutput {
    let opts = json!({ "rotaryBrake": true });
    engine::run_with(&super::read(&format!("assets/posts/{stem}.cps")), mch, &cnc::serialize(r), &opts)
        .unwrap_or_else(|e| panic!("{stem}: the stream posts or refuses by warning: {e}"))
}

/// The lines that state `letter` at 0.
fn zero_words(prog: &str, letter: char) -> Vec<&str> {
    prog.lines().filter(|l| word(l, letter).is_some_and(|v| v.abs() < 1e-9)).collect()
}

/// A B travel of 5..120 holds the leaned section (B20) but not B0: the
/// return from B20 to B0 would overtravel, so the post refuses it by name
/// and writes no B0.
#[test]
fn a_return_to_zero_outside_the_stated_travel_is_refused() {
    let mch = tilthead_with("B", 5.0, 120.0);
    for stem in ["fanuc", "doosan-dnm"] {
        let out = post_on(stem, &mch, &dump_of(&leaned_path(20.0), "Lean1", 1));
        let prog = &out.program;
        assert!(prog.lines().any(|l| word(l, 'B').is_some_and(|v| (v - 20.0).abs() < 1e-6)), "{stem}: the lean posts:\n{prog}");
        let refusal: Vec<&String> = out.warnings.iter().filter(|w| w.contains("rotary return to zero")).collect();
        assert_eq!(refusal.len(), 1, "{stem}: one named refusal: {:?}\n{prog}", out.warnings);
        assert!(
            refusal[0].contains("B20. to B0. leaves the B axis travel 5. to 120. degrees"),
            "{stem}: the refusal names the sweep and the travel: {}",
            refusal[0]
        );
        assert!(zero_words(prog, 'B').is_empty(), "{stem}: no B0 is written:\n{prog}");
    }
}

/// The same section on a travel that holds 0 posts its return as before,
/// with no refusal: the check judges the sweep, not the lean.
#[test]
fn a_return_to_zero_inside_the_stated_travel_posts() {
    let mch = tilthead_with("B", -5.0, 120.0);
    for stem in ["fanuc", "doosan-dnm"] {
        let out = post_on(stem, &mch, &dump_of(&leaned_path(20.0), "Lean1", 1));
        assert!(out.warnings.is_empty(), "{stem}: no refusal: {:?}\n{}", out.warnings, out.program);
        assert_eq!(zero_words(&out.program, 'B').len(), 1, "{stem}: one B0 at the program end:\n{}", out.program);
    }
}

/// The largest return of the tilt head: a lean of 110 degrees (inside the
/// stated -120..120) returns 110 degrees to B0 in one block.
#[test]
fn the_largest_return_is_the_held_lean_inside_the_travel() {
    for stem in ["fanuc", "doosan-dnm"] {
        let out = post_on(stem, &super::tilthead(), &dump_of(&leaned_path(110.0), "Lean110", 1));
        let prog = &out.program;
        assert!(out.warnings.is_empty(), "{stem}: no refusal: {:?}\n{prog}", out.warnings);
        let lines: Vec<&str> = prog.lines().collect();
        let zero = lines.iter().rposition(|l| word(l, 'B').is_some_and(|v| v.abs() < 1e-9)).unwrap_or_else(|| panic!("{stem}: B0:\n{prog}"));
        let held = lines[..zero].iter().rev().find_map(|l| word(l, 'B')).unwrap_or_else(|| panic!("{stem}: a held B:\n{prog}"));
        assert!((held - 110.0).abs() < 1e-6, "{stem}: the return turns from B110 ({held}):\n{prog}");
    }
}
