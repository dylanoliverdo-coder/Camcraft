//! #10179: no place that the nose passes is left out of the read. The two jobs of the review of #10226, and the places of the same
//! class: a leaning nose that only crosses the block between the ends of a move, stock ahead of a cutter with no shank and no
//! holder, and the copies of a pattern folder. Each job is a whole program, and each silent one has the nose in the stock by its
//! posted numbers.
//!
//! Provenance: the numbers of the review; our own shapes.

use super::*;

/// The posted places of the last tool, each number modal. No line of the machine's own zero is in it.
pub(super) fn posted(nc: &str) -> Vec<[f64; 3]> {
    let after = nc.rfind("M06").or_else(|| nc.rfind("M6")).expect("a tool change");
    let (mut at, mut out) = ([f64::NAN; 3], Vec::new());
    for line in nc[after..].lines().filter(|l| !l.contains("G28") && !l.contains("G53") && !l.starts_with('(')) {
        for word in line.split_whitespace() {
            for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                if let Some(v) = word.strip_prefix(letter).and_then(|v| v.parse().ok()) {
                    at[k] = v;
                }
            }
        }
        if at.iter().all(|v| v.is_finite()) {
            out.push(at);
        }
    }
    out
}

/// The slot of the review at B60 beside a block that is `wide` in Y, from Y -`end` to `end`; `more` mm on the shank of the tool.
fn over_the_block(tag: &str, nose: Nose, row: (f64, f64), more: f64) -> Job {
    beside_the_block(tag, nose, row, more, -70.0)
}

/// The same with the plane at another X.
fn beside_the_block(tag: &str, nose: Nose, (wide, end): (f64, f64), more: f64, x: f64) -> Job {
    let mut job = Job::new(tag, nose, 110.0, [160.0, wide, 100.0]);
    job.tool("T10", "end_mill", 10.0, [25.0, 15.0 + more, 30.0]);
    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let tilt = json!({ "basis_version": 1, "a_deg": 0.0, "b_deg": 60.0, "origin": [x, 0.0, 100.0] });
    job.op("slot", "T10", "C3", [250.0, 99.0], json!({
        "tilt": tilt, "a": [-end, 0.0], "b": [end, 0.0], "width": 11.0, "stepdown": 20.0, "clearance_z": at(330.0), "retract_z": at(325.0)
    }));
    job
}

/// The nose goes 4.9 mm under the top of the block over its whole width. Both ends of the move are past the block in the last three.
#[test]
fn a_leaning_nose_that_crosses_the_block_between_two_ends_is_named() {
    let axis = [60f64.to_radians().sin(), 60f64.to_radians().cos()];
    for (i, row) in [(120.0, 80.0), (20.0, 40.0), (60.0, 80.0), (20.0, 80.0), (20.0, 57.0)].into_iter().enumerate() {
        let mut job = over_the_block(&format!("crosses_{i}"), Nose::Whole, row, 0.0);
        let nc = job.assert_named("C3", LEANS);
        // The low side of the face, 70 mm along the tool and 45 mm across it, from the posted tips.
        let low = posted(&nc).into_iter().map(|q| [q[0] + 70.0 * axis[0] + 45.0 * axis[1], q[1], q[2] + 70.0 * axis[1] - 45.0 * axis[0]]);
        let cut: Vec<_> = low.filter(|q| q[2] < 100.0).collect();
        assert!(cut.iter().any(|q| q[1] < 0.0) && cut.iter().any(|q| q[1] > 0.0), "{row:?}: the move goes from one side to the other: {cut:?}");
        assert!(cut.iter().all(|q| q[0].abs() < 80.0 && (95.0..96.0).contains(&q[2])), "{row:?}: {cut:?}");
    }
    // 12 mm more along the tool is 6 mm higher, and the nose is over the block.
    over_the_block("crosses_long", Nose::Whole, (60.0, 80.0), 12.0).assert_right();
    // The same where the width of the body is not stated.
    over_the_block("crosses_bare", Nose::No, (60.0, 80.0), 0.0).assert_named("C3", LEANS);
}

/// Six slots with the long tool leave a rib X -4 to 4 on a floor at Z 10.
pub(super) fn rib(job: &mut Job) {
    for (i, x) in [-52.0, -33.0, -14.0, 14.0, 33.0, 52.0].into_iter().enumerate() {
        job.slot("LONG", &format!("R{i}"), x, 20.0, [100.0, 10.0]);
    }
}

/// One slot through the rib with a tool that is all flute, `flute` mm from the tip to the nose.
pub(super) fn through_the_rib(job: &mut Job, flute: f64, end: f64, stepdown: f64) {
    job.tool("F10", "end_mill", 10.0, [flute, 0.0, 0.0]);
    job.op("slot", "F10", "C2", [100.0, 12.0], json!({ "a": [0.0, -end], "b": [0.0, end], "width": 10.0, "stepdown": stepdown }));
}

/// The nose is over the rib before the cutter is there, and no shank and no holder is there for another law to read.
#[test]
fn a_rib_ahead_of_a_tool_that_is_all_flute_holds_the_post() {
    for (tag, end) in [("rib", 120.0), ("rib_near", 80.0)] {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        rib(&mut job);
        through_the_rib(&mut job, 70.0, end, 88.0);
        job.assert_held("C2", "18.0");
    }
    // The program that posts where no nose is stated: the face is at Z 82 from one side of the block to the other.
    let mut job = Job::new("rib_bare", Nose::No, 110.0, [100.0, 120.0, 100.0]);
    rib(&mut job);
    through_the_rib(&mut job, 70.0, 120.0, 88.0);
    let nc = job.post().expect("only the nose is in the way");
    let low: Vec<_> = posted(&nc).into_iter().filter(|q| q[2] + 70.0 < 100.0).collect();
    assert!(low.iter().any(|q| q[1] < -60.0) && low.iter().any(|q| q[1] > 60.0) && low.iter().all(|q| q[2] == 12.0), "{low:?}");
    // The length of the finding is enough, and so are levels that leave the rib lower than the nose each time.
    for (tag, flute, stepdown) in [("rib_long", 88.0, 88.0), ("rib_levels", 70.0, 22.0)] {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        rib(&mut job);
        through_the_rib(&mut job, flute, 120.0, stepdown);
        job.assert_right();
    }
}

/// The same rib in the stock that a setup before left, and on a round.
#[test]
fn a_rib_of_the_setup_before_and_on_a_round_is_met() {
    for (tag, source) in [("rib_from", "from_previous"), ("rib_own", "own")] {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        job.c.ok("add_setup", json!({ "name": "S1" }));
        rib(&mut job);
        job.c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
        job.c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": source }));
        through_the_rib(&mut job, 70.0, 120.0, 88.0);
        let (found, line) = job.verify();
        assert!(found.len() == 1 && found[0].0.contains("C2") && found[0].1.contains("goes 18.0 mm"), "{tag}: {found:?} {line}");
    }
    let mut job = Job::new("rib_round", Nose::Whole, 110.0, [100.0, 100.0, 100.0]);
    job.c.ok("set_stock", json!({ "cylinder": { "diameter": 110.0, "height": 100.0 }, "origin": [0.0, 0.0, 0.0] }));
    rib(&mut job);
    through_the_rib(&mut job, 70.0, 120.0, 88.0);
    job.assert_held("C2", "18.0");
}

/// A copy in a pattern folder is where the nose goes too: over the stock that the setup before left past the block of this one, and
/// with a tool that leans.
#[test]
fn a_copy_that_comes_to_the_stock_is_named() {
    let mut job = Job::new("copy_standing", Nose::Whole, 110.0, [300.0, 120.0, 100.0]);
    job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
    job.c.ok("add_setup", json!({ "name": "S1" }));
    job.slot("LONG", "C1", 0.0, 92.0, [100.0, 10.0]);
    job.c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
    job.c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": "own" }));
    job.c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 120.0, "dz": 10.0 }, "origin": [0.0, 0.0, 0.0] }));
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    let pattern = json!({ "type": "linear", "dir": [1, 0], "count": 2, "spacing": 105.0 });
    job.c.ok("create_pattern_folder", json!({ "pattern": pattern, "members": ["C2"] }));
    job.c.ok("generate", json!({}));
    let (found, line) = job.verify();
    assert!(!found.is_empty() || (line.contains(LINE) && line.contains("C2")), "the copy at X 105 is 22 mm in the wall: {found:?} {line}");

    // At X -270 the nose is past the block. The copy 200 mm further on has it over the block.
    let beside = |tag: &str, folder: bool| {
        let mut job = beside_the_block(tag, Nose::Whole, (60.0, 80.0), 0.0, -270.0);
        if folder {
            let pattern = json!({ "type": "linear", "dir": [1, 0], "count": 2, "spacing": 200.0 });
            job.c.ok("create_pattern_folder", json!({ "pattern": pattern, "members": ["C3"] }));
            job.c.ok("generate", json!({}));
        }
        job.verify()
    };
    let (found, line) = beside("lean_alone", false);
    assert!(found.is_empty() && !line.contains(LINE), "{found:?} {line}");
    let (found, line) = beside("lean_copy", true);
    assert!(found.is_empty() && line.contains(LINE) && line.contains("C3"), "{found:?} {line}");
}
