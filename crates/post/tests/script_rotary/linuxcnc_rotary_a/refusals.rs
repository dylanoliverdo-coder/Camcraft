//! #6743: each named 4th-axis refusal of the LinuxCNC post, one pin per
//! cause. A stream that reaches the refusal posts its named warning (one
//! per program) and never the move it refuses.
//!
//! Provenance: original record streams over our own machine files and
//! post. No vendor material.
//!
//! Gate map (M4.4): covers assets/posts/linuxcnc.cps,
//! assets/machines/linuxcnc-4axis.mch, camcraft_post::post::engine.

use super::{mirrored, mv, on, post, section, words, FOUR, POST};
use camcraft_post::cl::MoveKind;
use camcraft_post::post::{cnc, engine, probe_rec};
use serde_json::{json, Value};

/// The one warning of `out`, which must name `cause`.
fn refused(out: &engine::PostOutput, cause: &str) {
    assert_eq!(out.warnings.len(), 1, "{:?}\n{}", out.warnings, out.program);
    assert!(out.warnings[0].contains(cause), "want {cause:?} in {:?}\n{}", out.warnings, out.program);
}

/// The 4-axis machine file with one of its texts replaced.
fn four_with(from: &str, to: &str) -> Value {
    assert!(FOUR.contains(from), "the machine file states {from:?}");
    mirrored(&FOUR.replace(from, to))
}

const TRAVEL: &str = r#""travel": { "min": -3600.0, "max": 3600.0 }"#;

/// A section that indexes to A0 on a 10 mm radius and then feeds X+A to
/// `a` at `feed` (mm/min).
fn turn_to(a: f64, feed: Option<f64>) -> String {
    let mut cut = on(MoveKind::Feed, 5.0, 10.0, a);
    if let cnc::Record::Move(m) = &mut cut {
        m.feed = feed;
    }
    let moves = vec![on(MoveKind::Rapid, 0.0, 30.0, 0.0), on(MoveKind::Feed, 0.0, 10.0, 0.0), cut];
    cnc::serialize(&section("Wrap", moves))
}

/// A section indexed to A90, then `rest`.
fn side(rest: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let mut moves = vec![on(MoveKind::Rapid, 10.0, 40.0, 90.0), on(MoveKind::Feed, 10.0, 20.0, 90.0)];
    moves.extend(rest);
    section("Side", moves)
}

fn at_a90(rest: Vec<cnc::Record>) -> String {
    cnc::serialize(&side(rest))
}

fn arc(abc: [f64; 3]) -> cnc::Record {
    let t = abc[0].to_radians();
    cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Feed,
        x: 15.0,
        y: -20.0 * t.sin(),
        z: 20.0 * t.cos(),
        feed: Some(600.0),
        center: Some((12.5, -20.0 * t.sin())),
        ccw: true,
        plane: Default::default(),
        abc: Some(abc),
    })
}

#[test]
fn an_inverted_axis_or_a_flipped_wcs_is_refused_by_name() {
    // The engine refuses a tilted move on an inverted axis itself: the
    // post's own refusal is the upright section on the A machine.
    let flat = || section("Flat", vec![mv(MoveKind::Rapid, 0.0, 0.0, 30.0, None)]);
    let mut mch = mirrored(FOUR);
    mch["invertedAxes"] = json!(["Y"]);
    let out = post(&mch, &cnc::serialize(&flat()));
    refused(&out, "move in operation Flat on LinuxCNC 4-axis with an inverted axis or a flipped WCS");
    assert!(!out.program.contains("Z30"), "{}", out.program);

    let mut flipped = vec![cnc::Record::Param { name: "WcsFlip".into(), value: json!("Y") }];
    flipped.extend(flat());
    let out = post(&mirrored(FOUR), &cnc::serialize(&flipped));
    refused(&out, "move in operation Flat on LinuxCNC 4-axis with an inverted axis or a flipped WCS");
    assert!(!out.program.contains("Z30"), "{}", out.program);
}

#[test]
fn an_upright_section_after_a_tilted_one_with_no_a_angle_is_refused() {
    let mut r = side(vec![]);
    r.extend(section("Flat", vec![mv(MoveKind::Rapid, 0.0, 0.0, 30.0, None), mv(MoveKind::Feed, 0.0, 0.0, 20.0, None)]));
    let out = post(&mirrored(FOUR), &cnc::serialize(&r));
    refused(&out, "move in operation Flat states no A angle after A90");
    assert_eq!(words(&out.program, 'A'), ["A90"], "{}", out.program);
}

#[test]
fn a_move_with_no_a_angle_inside_an_indexed_operation_is_refused() {
    let out = post(&mirrored(FOUR), &at_a90(vec![mv(MoveKind::Feed, 30.0, 0.0, 20.0, None)]));
    refused(&out, "states no A angle while the operation holds A90");
}

#[test]
fn an_arc_that_turns_a_is_refused_by_name() {
    let out = post(&mirrored(FOUR), &at_a90(vec![arc([100.0, 0.0, 0.0])]));
    refused(&out, "arc move in operation Side turns A - the post writes a turning A on straight G0 / G1 moves only");
    assert!(!out.program.split_whitespace().any(|w| matches!(w, "G2" | "G3")), "{}", out.program);
}

#[test]
fn an_arc_on_an_indexed_a_is_refused_by_name() {
    let out = post(&mirrored(FOUR), &at_a90(vec![arc([90.0, 0.0, 0.0])]));
    refused(&out, "arc move in operation Side on an indexed A - the indexed frame posts lines only");
    assert!(!out.program.split_whitespace().any(|w| matches!(w, "G2" | "G3")), "{}", out.program);
}

#[test]
fn simultaneous_motion_on_a_machine_with_no_a_rate_is_refused() {
    let mch = four_with(
        r#",
    "A": { "coordinate": 3, "max_normal_speed": 3600.0, "max_rapid_speed": 5400.0 }"#,
        "",
    );
    let out = post(&mch, &turn_to(10.0, Some(600.0)));
    refused(&out, "simultaneous 4-axis motion in operation Wrap (A changes inside the operation)");
    assert!(out.warnings[0].contains("states no A feed rate"), "{:?}", out.warnings);
    assert!(!out.program.contains("G93"), "{}", out.program);
}

#[test]
fn a_turn_past_the_a_travel_inside_an_operation_is_refused() {
    let mch = four_with(TRAVEL, r#""travel": { "min": -5.0, "max": 5.0 }"#);
    let out = post(&mch, &turn_to(10.0, Some(600.0)));
    refused(&out, "A10 in operation Wrap is beyond the A axis travel -5..5 degrees - A counts on through 360");
    assert_eq!(words(&out.program, 'A'), ["A0"], "{}", out.program);
}

#[test]
fn an_index_past_the_a_travel_is_refused() {
    let mch = four_with(TRAVEL, r#""travel": { "min": -45.0, "max": 45.0 }"#);
    let out = post(&mch, &at_a90(vec![]));
    assert_eq!(out.warnings, ["A90 in operation Side is beyond the A axis travel -45..45 degrees"], "{}", out.program);
    assert!(words(&out.program, 'A').is_empty(), "{}", out.program);
}

#[test]
fn an_index_with_retract_none_is_refused() {
    let opts = json!({"Units": "mm", "retractMode": "none"});
    let out = engine::run_with(POST, &mirrored(FOUR), &at_a90(vec![]), &opts).expect("the post runs");
    refused(&out, "the post turns A only after Z goes up, and the Retract option None states no height");
    assert!(words(&out.program, 'A').is_empty(), "{}", out.program);
}

#[test]
fn a_turn_from_an_unknown_start_is_refused() {
    // No clearance plane: the first traverse is refused, so X Y stay
    // unknown when the next move turns A.
    let moves = vec![on(MoveKind::Rapid, 0.0, 30.0, 0.0), on(MoveKind::Feed, 5.0, 10.0, 10.0)];
    let records: Vec<cnc::Record> = section("Wrap", moves)
        .into_iter()
        .filter(|r| !matches!(r, cnc::Record::Param { name, .. } if name.ends_with("Plane")))
        .collect();
    let out = post(&mirrored(FOUR), &cnc::serialize(&records));
    assert_eq!(out.warnings.len(), 2, "{:?}\n{}", out.warnings, out.program);
    assert!(out.warnings[0].contains("with no clearance height stated"), "{:?}", out.warnings);
    assert!(
        out.warnings[1].contains("a move that turns A in operation Wrap from a start point the post does not know"),
        "{:?}",
        out.warnings
    );
    assert!(!out.program.contains("A10"), "{}", out.program);
}

#[test]
fn a_turning_feed_with_no_feed_rate_is_refused() {
    let out = post(&mirrored(FOUR), &turn_to(10.0, None));
    refused(&out, "a feed that turns A in operation Wrap has no feed rate");
    assert!(!out.program.contains("A10"), "{}", out.program);
}

#[test]
fn a_feed_that_would_take_over_1000_minutes_is_refused() {
    let out = post(&mirrored(FOUR), &turn_to(10.0, Some(0.001)));
    refused(&out, "would take over 1000 minutes - its F word cannot be written");
    assert!(!out.program.contains("G93"), "{}", out.program);
}

#[test]
fn a_turn_that_still_bows_after_256_pieces_is_refused() {
    // A half turn on a 1 m radius: the machine holds still while the
    // part swings under the tip, far off the stream's chord.
    let moves = vec![
        on(MoveKind::Rapid, 0.0, 1000.0, 0.0),
        on(MoveKind::Feed, 0.0, 1000.0, 0.0),
        on(MoveKind::Feed, 0.0, 1000.0, 170.0),
    ];
    let out = post(&mirrored(FOUR), &cnc::serialize(&section("Swing", moves)));
    refused(&out, "off its path split 256 times - shorten the toolpath's segments");
    assert!(!out.program.contains("A170"), "{}", out.program);
}

#[test]
fn a_probe_retreat_on_an_indexed_a_is_refused() {
    let retreat = cnc::Record::Retreat(probe_rec::RetreatRec {
        delta: [0.0, 0.0, 1.0],
        expect: [0.0, 0.0, 21.0],
        feed: 60.0,
    });
    let out = post(&mirrored(FOUR), &at_a90(vec![retreat]));
    refused(&out, "probe retreat in operation Side on an A machine with no upright move before it in the section");
    assert!(!out.program.contains("G91 G1"), "{}", out.program);
}
