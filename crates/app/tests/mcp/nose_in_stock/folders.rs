//! #10179: the pattern folders ahead of the nose. A wall that copy 2 of an earlier cut took away is no wall, and a copy of the operation
//! that comes to a wall is in it. The first job is the one of the second review of #10226, and each has its control beside it.
//!
//! Provenance: the numbers of the review; our own shapes.

use camcraft_app::operation::nose_in_stock_memo::reads;

use super::*;

/// A block of 200 x 120 x 100 with the short tool, 70 mm to the nose.
pub(super) fn plate(tag: &str) -> Job {
    wide(tag, 200.0)
}

pub(super) fn wide(tag: &str, x: f64) -> Job {
    let mut job = Job::new(tag, Nose::Whole, 110.0, [x, 120.0, 100.0]);
    job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
    job
}

/// Two copies of `members`, `spacing` apart along X.
pub(super) fn folder(job: &mut Job, members: &[&str], spacing: f64, order: &str) {
    let pattern = json!({ "type": "linear", "dir": [1, 0], "count": 2, "spacing": spacing });
    job.c.ok("create_pattern_folder", json!({ "pattern": pattern, "members": members, "order": order }));
    job.c.ok("generate", json!({}));
}

/// `C1` clears X -50 to 30, and the nose of `C2` at X 0 needs 45 to each side: copy 2 of `C1` makes that room.
#[test]
fn a_wall_that_copy_2_of_an_earlier_cut_took_away_holds_nothing() {
    let mut job = plate("folder_ahead");
    job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    job.assert_held("C2", "22.0");
    folder(&mut job, &["C1"], 30.0, "by_tool");
    let nc = job.assert_right();
    // The same cuts with no folder.
    let mut job = plate("two_cuts");
    job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
    job.slot("LONG", "C1b", 20.0, 80.0, [100.0, 10.0]);
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    job.assert_right();
    assert!(deepest_at(&nc, [-50.0, 60.0]) < 0.0, "by the posted numbers: {nc}");

    // Copy 2 is only 10 mm further on, and the wall at X 40 stands.
    let mut job = plate("folder_ahead_narrow");
    job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    folder(&mut job, &["C1"], 10.0, "by_tool");
    job.assert_held("C2", "22.0");
}

/// The same with the short slot in the next setup, which takes the stock over.
#[test]
fn a_folder_of_the_setup_before_makes_room_too() {
    for (spacing, held) in [(30.0, false), (10.0, true)] {
        let mut job = plate(&format!("folder_setup_{spacing}"));
        job.c.ok("add_setup", json!({ "name": "S1" }));
        job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
        folder(&mut job, &["C1"], spacing, "by_tool");
        job.c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
        job.c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": "from_previous" }));
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        let (found, line) = job.verify();
        assert_eq!(!found.is_empty(), held, "{spacing}: {found:?} {line}");
        assert!(found.iter().all(|f| f.0.contains("C2") && f.1.contains("goes 22.0 mm")), "{found:?}");
    }
}

/// The nose that really strikes stays held: `C2` is in the folder too, and its copy at X 30 is 30 mm from the wall at X 60.
#[test]
fn a_copy_of_the_operation_that_comes_to_a_wall_is_held() {
    for order in ["by_tool", "by_part"] {
        let two = |tag: &str, at: f64, width: f64| {
            let mut job = plate(&format!("folder_both_{order}_{tag}"));
            job.slot("LONG", "C1", at, width, [100.0, 10.0]);
            job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
            folder(&mut job, &["C1", "C2"], 30.0, order);
            job
        };
        two("in", -10.0, 80.0).assert_held("C2", "22.0");
        two("clear", 0.0, 92.0).assert_right();
    }
    // By part, `C2` cuts its first place before copy 2 of `C1` is made: the wall from X 30 to the edge at X 60 stands.
    for order in ["by_tool", "by_part"] {
        let mut job = wide(&format!("folder_order_{order}"), 120.0);
        job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        folder(&mut job, &["C1", "C2"], 30.0, order);
        if order == "by_part" { job.assert_held("C2", "22.0") } else { drop(job.assert_right()) }
    }
}

/// The same operation is read one time for each edit, whoever asks, and an edit of anything that it reads makes it read again.
#[test]
fn a_read_is_kept_until_an_edit() {
    let mut job = channel("kept", Nose::Whole, 60.0, 0.0);
    let read = reads();
    job.assert_held("C2", "22.0");
    job.assert_held("C2", "22.0");
    assert_eq!(reads(), read, "two times `verify` and two times the post");
    // The stock changes the answer, and `C2` is as it was.
    let stock = |job: &mut Job, dz: f64| {
        job.c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 120.0, "dz": dz }, "origin": [0.0, 0.0, 0.0] }));
        job.c.ok("generate", json!({}));
    };
    stock(&mut job, 80.0);
    let (found, _) = job.verify();
    assert!(found.len() == 1 && found[0].1.contains("goes 2.0 mm"), "{found:?}");
    stock(&mut job, 100.0);
    job.assert_held("C2", "22.0");
    // So does a wider cut ahead.
    job.c.ok("edit_operation", json!({ "name": "C1", "params": { "width": 92.0 } }));
    job.c.ok("generate", json!({}));
    job.assert_right();
    assert!(reads() > read, "each edit was read");
}

/// How deep the nose of 90 mm goes into what stands outside of the channel `x`, by the last tool of the program.
fn deepest_at(nc: &str, x: [f64; 2]) -> f64 {
    let after = nc.rfind("M06").or_else(|| nc.rfind("M6")).expect("a tool change");
    let (mut at, mut deep) = ([f64::NAN; 3], f64::NEG_INFINITY);
    for line in nc[after..].lines().filter(|l| !l.contains("G28") && !l.contains("G53") && !l.starts_with('(')) {
        for word in line.split_whitespace() {
            for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                if let Some(v) = word.strip_prefix(letter).and_then(|v| v.parse().ok()) {
                    at[k] = v;
                }
            }
        }
        if at.iter().all(|v| v.is_finite()) && (at[0] - 45.0 < x[0] || at[0] + 45.0 > x[1]) {
            deep = deep.max(100.0 - at[2] - 70.0);
        }
    }
    deep
}
