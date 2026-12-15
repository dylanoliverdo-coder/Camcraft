//! #5191: simultaneous A on the Haas VF-2 + HRT210. The Haas post writes
//! an A that turns inside an operation (a wrapped or Rotary Parallel path)
//! after the PathPilot post's wrapped A (#796), with the Haas rules:
//! - every move that turns A, a turn of A alone too, is G93 G1 with F = 1
//!   over its time in minutes (Haas Mill Operator's Manual 96-8000 rev V,
//!   G93: "the F code value, when divided into 60, is the number of
//!   seconds that the motion takes to complete");
//! - that time is the longest of the tip's path relative to the part at the
//!   programmed feed, the turn at the machine's stated A rate and the X Y Z
//!   the block prints at the machine's linear feed;
//! - each move is split until the path its printed words run stays within
//!   the post's tolerance of the segment;
//! - a rapid that turns A is a G93 G1 at the machine's linear feed, never
//!   a G0 (the same manual: in rapid "the axes will arrive at the
//!   programmed position at different times");
//! - G94 comes back before any other motion and at the section's end;
//! - with the brake option, M11 comes just before the first G93 move and
//!   M10 after its G94 (the same manual: "program an M11 and/or M13 just
//!   before the G93");
//! - what the post cannot hold is refused by name.
//!
//! Provenance: our own tests over our own machine file and post. The A
//! rate the machine file states (4500 deg/min): Haas HRT Operator Manual
//! 96-5047 Rev L (June 2005), "75 deg./sec. for HRT210".
//!
//! The refusals are in `haas_wrapped_a_refusals.rs`, the feed and
//! tolerance limits of the printed words in `haas_wrapped_a_limits.rs`,
//! the streams and readers in `haas_wrapped_a_support.rs`.
//!
//! Gate map (M4.4): covers post::post (haas.cps wrapped A), post::machine
//! (rotary speeds mirror), app::posting (MACHINES registry).

use super::haas_wrapped_a_support::*;
use camcraft_app::cl::{CycleKind, MoveKind};
use camcraft_app::post::cnc;
use serde_json::json;

#[test]
fn the_hrt210_states_its_a_rate() {
    let m = mirrored();
    let rate = m["kinematics"]["static"]["rotaries"][0]["speeds"]["normal"].as_f64();
    assert_eq!(rate, Some(A_RATE), "{m}");
}

#[test]
fn a_long_xyz_move_takes_its_time_from_the_feed() {
    let out = run(&mirrored(), &wrap_stream(361.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(inverse_time(50.0, 600.0, 1.0, A_RATE), 11.999);
    let tail = after(&out.program, "G1 X0. Y0. Z0. F200.");
    assert_eq!(tail[1], "G93 G1 X50. Y0. Z0. A-1. F11.999", "{}", out.program);
    // The tip moves 50 mm in 1 / 11.999 min: never faster than F600.
    assert!(50.0 * f_of(tail[1]) <= 600.0);
}

#[test]
fn a_mostly_rotary_move_takes_its_time_from_the_a_rate() {
    let out = run(&mirrored(), &wrap_stream(361.0));
    let tail = after(&out.program, "G93 G1 X50. Y0. Z0. A-1. F11.999");
    // 90 degrees at 4500 deg/min is 0.02 min: F50, still in G93 (no word).
    assert_eq!(inverse_time(1.0, 600.0, 90.0, A_RATE), 50.0);
    assert_eq!(tail[1], "G1 X51. Y0. Z0. A-91. F50.", "{}", out.program);
}

#[test]
fn g94_comes_back_before_an_xyz_only_feed_and_a_turn_alone_is_g93_too() {
    let out = run(&mirrored(), &wrap_stream(361.0));
    let tail = after(&out.program, "G1 X51. Y0. Z0. A-91. F50.");
    assert_eq!(
        &tail[1..8],
        [
            "G94",
            "G1 X60. Y0. Z0. F600.",
            "G93 G1 X60. Y0. Z0. A-181. F50.",
            "G1 X60. Y0. Z0. A-271. F50.",
            "G1 X60. Y0. Z0. A-361. F50.",
            "G94",
            "G0 X60. Y0. Z40.",
        ],
        "{}",
        out.program
    );
}

#[test]
fn a_rapid_that_turns_a_is_a_g93_feed_at_the_machines_linear_feed() {
    let mut recs = head();
    let mut moves = approach();
    moves.extend([
        mv(MoveKind::Feed, 30.0, [10.0, 0.0, 0.0], Some(600.0)),
        mv(MoveKind::Rapid, 60.0, [20.0, 0.0, 0.0], None),
    ]);
    section(&mut recs, "TURNING RAPID", moves);
    let out = run(&mirrored(), &cnc::serialize(&recs));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    // The feed: 10 mm at F600 outlasts 30 degrees at the A rate. The
    // rapid: 30 degrees at the A rate outlasts 10 mm at the VF-2's feed.
    assert_eq!(inverse_time(10.0, 600.0, 30.0, A_RATE), 59.989);
    assert_eq!(inverse_time(10.0, LINEAR_FEED, 30.0, A_RATE), 150.0);
    let tail = after(&out.program, "G1 X0. Y0. Z0. F200.");
    assert_eq!(
        &tail[1..4],
        ["G93 G1 X10. Y0. Z0. A-30. F59.989", "G1 X20. Y0. Z0. A-60. F150.", "G94"],
        "{}",
        out.program
    );
    // Read the modal state through the whole program: no G0 in G93.
    let mut g93 = false;
    for line in out.program.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        if words.contains(&"G93") {
            g93 = true;
        }
        if words.contains(&"G94") {
            g93 = false;
        }
        if words.contains(&"G0") {
            assert!(!g93, "rapid in G93: {line}\n{}", out.program);
        }
    }
}

#[test]
fn a_counts_on_through_180_and_360_never_back_through_0() {
    let out = run(&mirrored(), &wrap_stream(361.0));
    let a: Vec<f64> = lines(&out.program)
        .iter()
        .flat_map(|l| l.split(' '))
        .filter_map(|w| w.strip_prefix('A').and_then(|v| v.parse().ok()))
        .collect();
    // The index to A0, the turning moves, then the next operation's index.
    assert_eq!(a, [0.0, -1.0, -91.0, -181.0, -271.0, -361.0, 0.0], "{}", out.program);
}

#[test]
fn the_next_operation_turns_a_back_at_the_safe_z() {
    let out = run(&mirrored(), &wrap_stream(361.0));
    let tail = after(&out.program, "(OPERATION: TOP - G54)");
    let i = tail.iter().position(|l| *l == "G0 A0.").unwrap_or_else(|| panic!("{}", out.program));
    assert_eq!(tail[i - 1], "G53 G0 Z0.", "{}", out.program);
}

#[test]
fn a_section_that_ends_in_g93_restates_g94() {
    let mut recs = head();
    let mut w = approach();
    w.push(mv(MoveKind::Feed, 30.0, [10.0, 0.0, 0.0], Some(600.0)));
    section(&mut recs, "SHORT", w);
    let out = run(&mirrored(), &cnc::serialize(&recs));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let tail = after(&out.program, "G1 X0. Y0. Z0. F200.");
    assert!(tail[1].starts_with("G93 G1 X10. Y0. Z0. A-30. F"), "{}", out.program);
    assert_eq!(tail[2], "G94", "{}", out.program);
}

#[test]
fn the_brake_option_frees_a_before_g93_and_clamps_it_after_g94() {
    let out = run_opts(&mirrored(), &wrap_stream(361.0), &json!({ "Units": "mm", "rotaryBrake": true }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let l = lines(&out.program);
    let mut stretches = 0;
    for (i, line) in l.iter().enumerate() {
        if line.starts_with("G93 ") {
            assert_eq!(l[i - 1], "M11", "{}", out.program);
            stretches += 1;
        }
        if *line == "G94" {
            assert_eq!(l[i + 1], "M10", "{}", out.program);
        }
    }
    assert_eq!(stretches, 2, "{}", out.program);
    // Two indexes and two G93 stretches: every M11 answered by an M10.
    assert_eq!(l.iter().filter(|x| **x == "M11").count(), 4, "{}", out.program);
    assert_eq!(l.iter().filter(|x| **x == "M10").count(), 4, "{}", out.program);
}

/// A feed that turns A 90 degrees from 10 mm above the axis to the point
/// it turns to: the stream's move is the straight chord between the two,
/// but the machine moves Y Z in a line while A turns, so the post splits
/// it until every piece stays within 0.005 mm of the chord. Every posted
/// point, turned back into the part, lies on the chord, and every piece
/// is held to both the A rate and the feed.
#[test]
fn a_turning_move_off_the_axis_is_split_onto_its_chord() {
    let mut recs = head();
    let w = vec![
        mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 40.0], None),
        mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 15.0], None),
        mv(MoveKind::Plunge, 0.0, [0.0, 0.0, 10.0], Some(200.0)),
        mv(MoveKind::Feed, 90.0, [0.0, 0.0, 10.0], Some(600.0)),
    ];
    section(&mut recs, "TURN", w);
    let out = run(&mirrored(), &cnc::serialize(&recs));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let tail = after(&out.program, "G1 X0. Y0. Z10. F200.");
    let turns: Vec<&str> = tail[1..].iter().copied().take_while(|l| l.contains(" A")).collect();
    assert!(turns.len() >= 16, "split: {turns:?}\n{}", out.program);
    assert!(turns[0].starts_with("G93 G1 "), "{}", out.program);
    assert!(turns.last().is_some_and(|l| l.contains(" A-90. ")), "{}", out.program);
    let (mut a0, mut p0) = (0.0_f64, [0.0_f64, 10.0_f64]);
    for l in &turns {
        let (y, z, a) = (word(l, 'Y'), word(l, 'Z'), tool_angle(l));
        let (s, c) = a.to_radians().sin_cos();
        let p = [y * c - z * s, y * s + z * c];
        // The chord from (Y0 Z10) to (Y-10 Z0): y - z + 10 = 0.
        assert!((p[0] - p[1] + 10.0).abs() / 2f64.sqrt() <= 0.003, "off the chord: {l}");
        let minutes = 1.0 / f_of(l);
        let len = ((p[0] - p0[0]).powi(2) + (p[1] - p0[1]).powi(2)).sqrt();
        assert!(minutes >= (a - a0).abs() / A_RATE - 1e-9, "A rate passed: {l}");
        assert!(minutes >= len / 600.0 - 1e-9, "feed passed: {l}");
        (a0, p0) = (a, p);
    }
}

#[test]
fn the_hrt210_posts_wrapped_a_past_four_turns() {
    let mut recs = head();
    let mut moves = approach();
    for k in 1..=16 {
        moves.push(mv(MoveKind::Feed, f64::from(k) * 90.0, [f64::from(k) * 5.0, 0.0, 0.0], Some(600.0)));
    }
    moves.push(mv(MoveKind::Feed, 1500.0, [85.0, 0.0, 0.0], Some(600.0)));
    moves.push(mv(MoveKind::Rapid, 1500.0, [85.0, 0.0, 40.0], None));
    section(&mut recs, "WRAP", moves);
    let out = run(&mirrored(), &cnc::serialize(&recs));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains(" A-1500. "), "{}", out.program);
}

/// A drill cycle at A0, then a rapid that turns A and ends over the same
/// hole: an open group's chain would swallow it as the cycle's retract.
/// The turn ends the group first.
#[test]
fn a_move_that_turns_a_ends_an_open_cycle_group() {
    let mut recs = head();
    let mut w = approach(); // moves 0..2
    w.push(cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Drill,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -5.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 3,
        feed: Some(100.0),
    }));
    w.push(mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 2.0], None));
    w.push(mv(MoveKind::Plunge, 0.0, [0.0, 0.0, -5.0], Some(100.0)));
    w.push(mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 2.0], None));
    // World X0 Y0 at A30: over the hole.
    w.push(mv(MoveKind::Rapid, 30.0, [0.0, 2.0 * 30f64.to_radians().tan(), 2.0], None));
    section(&mut recs, "DRILL THEN TURN", w);
    let out = run(&mirrored(), &cnc::serialize(&recs));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let l = lines(&out.program);
    let i = l.iter().position(|x| x.starts_with("G93 ")).unwrap_or_else(|| panic!("no G93\n{}", out.program));
    assert_eq!(l[i - 1], "G80", "{}", out.program);
    // The tip stands off the axis, so the turn is split: its last piece ends at A-30.
    let g94 = l[i..].iter().position(|x| *x == "G94").map(|j| i + j).unwrap_or_else(|| panic!("{}", out.program));
    assert!(l[g94 - 1].contains(" A-30. "), "{}", out.program);
}
