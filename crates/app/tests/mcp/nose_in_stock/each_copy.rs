//! #10179: a strike of the nose at a copy of a pattern folder is held where each cut before it can be read: with copy 1 off, with a
//! member that the order "by part" cuts after the reader, and on a plate with many copies. Each job has its control beside it.
//!
//! Provenance: the numbers of the third review of #10226; our own shapes.

use super::folders::{folder, plate, wide};
use super::whole_move::{posted, rib, through_the_rib};
use super::*;

const COPY: &str = "a copy in a pattern folder or the block of a different folder is near";

/// The key of the folder that holds `member`.
pub(super) fn folder_of(job: &mut Job, member: &str) -> Value {
    let all = job.c.ok("get_job", json!({}));
    let rows = all["pattern_folders"].as_array().expect("the folders");
    let holds = |row: &&Value| row["members"].as_array().is_some_and(|m| m.contains(&json!(member)));
    rows.iter().find(holds).expect("the folder")["key"].clone()
}

/// Copy 1 of the folder that holds `member` is off.
fn first_off(job: &mut Job, member: &str) {
    let key = folder_of(job, member);
    job.c.ok("set_pattern_instance_enabled", json!({ "name": key, "instance": 1, "enabled": false }));
    job.c.ok("generate", json!({}));
}

/// The job of the review: the two cuts are in one folder, the second copy is 80 mm further on, and copy 1 is off. Its place has no cut,
/// and the one at X 40 has the nose in the two walls of a channel that is too narrow.
#[test]
fn a_strike_with_copy_1_off_is_held() {
    let job = |tag: &str, width: f64, order: &str, first: bool| {
        let mut job = plate(&format!("off_{tag}_{order}"));
        job.slot("LONG", "C1", -40.0, width, [100.0, 10.0]);
        job.slot("T10", "C2", -40.0, 11.0, [10.0, 8.0]);
        folder(&mut job, &["C1", "C2"], 80.0, order);
        if !first {
            first_off(&mut job, "C2");
        }
        job
    };
    for order in ["by_tool", "by_part"] {
        job("first", 60.0, order, false).assert_held("C2", "22.0");
        job("both", 60.0, order, true).assert_held("C2", "22.0");
        let nc = job("wide", 92.0, order, false).assert_right();
        assert!(posted(&nc).iter().all(|q| (q[0] - 40.0).abs() < 1.0), "copy 2 alone is in the program: {nc}");
    }
    // The same cuts as plain operations at the place of copy 2.
    let mut job = plate("off_plain");
    job.slot("LONG", "C1", 40.0, 60.0, [100.0, 10.0]);
    job.slot("T10", "C2", 40.0, 11.0, [10.0, 8.0]);
    job.assert_held("C2", "22.0");
}

/// The cut that copy 1 would make at its own place takes the wall X -35 to -30 away. It is not in the program.
#[test]
fn a_cut_at_the_copy_that_is_off_makes_no_room() {
    for (tag, width, held) in [("stands", 80.0, true), ("gone", 92.0, false)] {
        let mut job = plate(&format!("off_room_{tag}"));
        job.slot("LONG", "C0", 60.0, 40.0, [100.0, 10.0]);
        job.slot("LONG", "C1", 0.0, width, [100.0, 10.0]);
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        folder(&mut job, &["C1", "C2"], 10.0, "by_tool");
        first_off(&mut job, "C2");
        if held { job.assert_held("C2", "22.0") } else { drop(job.assert_right()) }
    }
}

/// `C2` has room at copy 1 by two cuts outside of the folder. At copy 2 it has the walls of `C1` at 40 mm to each side, and `C3`, which
/// is cut after it, takes one of them away at copy 1 only in the order "by part".
#[test]
fn a_member_after_the_reader_is_read_by_part() {
    let job = |tag: &str, order: &str, right_wall: bool| {
        let mut job = wide(&format!("after_{tag}_{order}"), 400.0);
        for (i, x) in [-45.0, 45.0].into_iter().enumerate() {
            job.slot("LONG", &format!("W{i}"), x, 20.0, [100.0, 10.0]);
        }
        if !right_wall {
            job.slot("LONG", "W2", 145.0, 20.0, [100.0, 10.0]);
        }
        job.slot("LONG", "C1", 0.0, 80.0, [100.0, 10.0]);
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        job.slot("LONG", "C3", 57.0, 20.0, [100.0, 10.0]);
        folder(&mut job, &["C1", "C2", "C3"], 100.0, order);
        job
    };
    job("wall", "by_part", true).assert_held("C2", "22.0");
    job("clear", "by_part", false).assert_right();
    // By tool, each copy of `C3` comes after each copy of `C2`.
    job("clear", "by_tool", false).assert_held("C2", "22.0");
}

/// The rib at X 0 stands until copy 1 of the operation itself has cut it. Copy 2 is 30 mm further on, with the nose over that place.
#[test]
fn the_copies_of_the_operation_before_make_room() {
    let job = |tag: &str| {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        rib(&mut job);
        through_the_rib(&mut job, 70.0, 120.0, 22.0);
        folder(&mut job, &["C2"], 30.0, "by_tool");
        job
    };
    job("own_copies").assert_right();
    let mut job = job("own_copies_off");
    first_off(&mut job, "C2");
    job.assert_held("C2", "18.0");
}

/// A suppressed cut is at no copy.
#[test]
fn a_suppressed_cut_makes_no_room_at_a_copy() {
    let mut job = plate("off_suppressed");
    job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    folder(&mut job, &["C1"], 30.0, "by_tool");
    job.assert_right();
    job.c.ok("set_operation_suppressed", json!({ "name": "C1", "suppressed": true }));
    let (found, line) = job.verify();
    assert!(found.len() == 1 && found[0].0.contains("C2"), "the walls stand: {found:?} {line}");
}

/// A cut that leans is not read as columns. It can have taken the wall away, so the nose is named, not held.
#[test]
fn a_copy_that_cannot_be_read_holds_nothing() {
    let mut job = plate("off_lost");
    job.slot("LONG", "C1", 0.0, 60.0, [100.0, 10.0]);
    let tilt = json!({ "basis_version": 1, "a_deg": 0.0, "b_deg": 5.0, "origin": [-60.0, 0.0, 100.0] });
    let along = json!({ "tilt": tilt, "a": [-60.0, -80.0], "b": [-60.0, 80.0], "width": 21.0, "stepdown": 2.0 });
    job.op("slot", "LONG", "LEAN", [100.0, 98.0], along);
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    folder(&mut job, &["LEAN"], 30.0, "by_tool");
    first_off(&mut job, "LEAN");
    let (found, line) = job.verify();
    assert!(found.is_empty() && [LINE, COPY, "C2"].iter().all(|t| line.contains(t)), "{found:?} {line}");
}

/// A channel, 44 mm wide and 82 mm deep, and a finish of many moves that is copied along it: the strike is the same one at each copy.
#[test]
fn a_folder_with_many_copies_is_held_at_its_first_place() {
    let job = |tag: &str, copies: u32, stepdown: f64, more: f64| {
        let long = 80.0 + 0.5 * f64::from(copies);
        let mut job = Job::new(tag, Nose::Whole, 110.0, [60.0, long, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0 + more, 30.0]);
        let along = |a: f64, b: f64, width: f64, stepdown: f64| json!({ "a": [0.0, a], "b": [0.0, b], "width": width, "stepdown": stepdown });
        job.op("slot", "LONG", "P", [100.0, 18.0], along(30.0 - long / 2.0, long / 2.0 - 30.0, 44.0, 20.0));
        job.op("slot", "T10", "F", [19.0, 18.0], along(38.0 - long / 2.0, 40.0 - long / 2.0, 10.5, stepdown));
        let pattern = json!({ "type": "linear", "dir": [0, 1], "count": copies, "spacing": 0.5 });
        job.c.ok("create_pattern_folder", json!({ "pattern": pattern, "members": ["F"], "order": "by_tool" }));
        job.c.ok("generate", json!({}));
        job
    };
    job("many", 60, 0.02, 0.0).assert_held("F", "12.0");
    job("few", 3, 0.5, 0.0).assert_held("F", "12.0");
    job("few_long", 3, 0.5, 12.0).assert_right();
}

/// #9850 with #10179: `C1` is in the folder and `C2` is not. Only copy 1 of `C1`, which is off, makes room for the nose on the side of
/// X -45. That cut is not in the program, so the nose is in the stock there.
#[test]
fn a_cut_of_the_disabled_copy_1_makes_no_room() {
    let job = |tag: &str, first: bool| {
        let mut job = plate(&format!("only_disabled_{tag}"));
        job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        folder(&mut job, &["C1"], 30.0, "by_tool");
        if !first {
            first_off(&mut job, "C1");
        }
        job
    };
    job("on", true).assert_right();
    job("off", false).assert_held("C2", "22.0");
}
