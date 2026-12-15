//! #6732: the Haas post turns A back to 0 at the program end (`aHome`)
//! with one G0 from the last A word. The pins:
//! - on a table that states no travel (the HRT210 turns continuously) the
//!   return goes back through each turn the program counted on: the
//!   largest return is the program's own count of turns (here 361
//!   degrees);
//! - on a table that states a travel, the whole sweep from the last word to
//!   A0 must lie inside it; a sweep that leaves it is refused by name and
//!   no `G0 A0.` is written.
//!
//! Provenance: our own tests over our own machine file and post.
//!
//! Gate map (M4.4): covers post::post (haas.cps program end), post::machine
//! (rotary travel mirror).

use super::haas_wrapped_a_support::*;
use camcraft_app::cl::MoveKind;
use serde_json::{Value, json};

/// One operation that starts at tool angle `start` and turns A on to
/// `end` (cumulative), then lifts. No later operation: the program end
/// holds the last word.
fn ends_turned(start: f64, end: f64) -> String {
    let mut recs = head();
    let mut w = vec![
        mv(MoveKind::Rapid, start, [0.0, 0.0, 40.0], None),
        mv(MoveKind::Rapid, start, [0.0, 0.0, 5.0], None),
        mv(MoveKind::Plunge, start, [0.0, 0.0, 0.0], Some(200.0)),
    ];
    let mut a = start;
    while a + 90.0 < end {
        a += 90.0;
        w.push(mv(MoveKind::Feed, a, [0.0, 0.0, 0.0], Some(600.0)));
    }
    w.push(mv(MoveKind::Feed, end, [0.0, 0.0, 0.0], Some(600.0)));
    w.push(mv(MoveKind::Rapid, end, [0.0, 0.0, 40.0], None));
    section(&mut recs, "WRAP", w);
    camcraft_app::post::cnc::serialize(&recs)
}

/// The HRT210 with a stated A travel `lo..hi` (A words, degrees).
fn with_travel(lo: f64, hi: f64) -> Value {
    let mut m = mirrored();
    let rs = m["kinematics"]["static"]["rotaries"].as_array_mut().unwrap_or_else(|| panic!("the HRT210 states its rotary"));
    rs[0]["travel"] = json!([lo, hi]);
    m
}

/// The A words from the last cutting word to M30.
fn end_a_words(nc: &str) -> Vec<&str> {
    let l = lines(nc);
    let m30 = l.iter().position(|x| *x == "M30").unwrap_or_else(|| panic!("M30:\n{nc}"));
    l[..m30].iter().copied().filter(|x| x.split(' ').any(|w| w.starts_with('A'))).collect()
}

#[test]
fn a_continuous_table_turns_back_through_each_counted_turn_at_the_end() {
    let out = run(&mirrored(), &ends_turned(0.0, 361.0));
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    let a = end_a_words(&out.program);
    let n = a.len();
    assert!(n >= 2, "{a:?}\n{}", out.program);
    // The last cutting word holds A-361 (table_rh: minus the tool angle);
    // the program end returns 361 degrees to A0 in one G0.
    assert!(a[n - 2].split(' ').any(|w| w == "A-361."), "the held word: {a:?}\n{}", out.program);
    assert_eq!(a[n - 1], "G0 A0.", "{}", out.program);
}

#[test]
fn a_return_to_0_outside_the_stated_travel_is_refused() {
    // The job runs A-30 .. A-361, inside -400..-10; A0 is not.
    let out = run(&with_travel(-400.0, -10.0), &ends_turned(30.0, 361.0));
    let refusal: Vec<&String> = out.warnings.iter().filter(|w| w.contains("A return to 0")).collect();
    assert_eq!(refusal.len(), 1, "one named refusal: {:?}\n{}", out.warnings, out.program);
    assert!(
        refusal[0].contains("(A-361. to A0.) leaves the A axis travel -400 to -10 degrees"),
        "names the sweep and the travel: {}",
        refusal[0]
    );
    assert!(!lines(&out.program).contains(&"G0 A0."), "no A0 is written:\n{}", out.program);
}

#[test]
fn a_return_to_0_inside_the_stated_travel_posts() {
    let out = run(&with_travel(-400.0, 10.0), &ends_turned(30.0, 361.0));
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    assert_eq!(end_a_words(&out.program).last().copied(), Some("G0 A0."), "{}", out.program);
}
