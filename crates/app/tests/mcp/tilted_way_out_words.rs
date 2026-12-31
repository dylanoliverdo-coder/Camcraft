//! #9847: the text of the hold names a repair that can work. Where the machine does
//! not say what its rotaries turn, it is the machine file. Where the machine says it
//! and the check does not read it, the text does not send the user to the file. Near
//! 180 degrees a larger clearance height only takes the tool further down.
//!
//! Provenance: our own parts and machine files, written by these tests.
//!
//! Gate map (M4.4): covers app::operation (tilted_retract), app::fixture_table_head,
//! sim::verify (warning_text).

use super::*;

/// Calls `edit` for each object of `v`; how many it changed.
fn each(v: &mut Value, edit: &mut dyn FnMut(&mut serde_json::Map<String, Value>) -> bool) -> usize {
    match v {
        Value::Object(m) => {
            let mine = usize::from(edit(m));
            mine + m.values_mut().map(|v| each(v, edit)).sum::<usize>()
        }
        Value::Array(a) => a.iter_mut().map(|v| each(v, edit)).sum(),
        _ => 0,
    }
}

fn named(m: &serde_json::Map<String, Value>, name: &str) -> bool {
    m.get("name").and_then(Value::as_str) == Some(name)
}

/// A saved job whose machine does not say what its rotaries turn is read as a
/// head: only a stated table clears it. The repair is the machine file.
#[test]
fn a_machine_that_does_not_state_its_rotaries_is_held() {
    let mut job = Job::issue("unstated", ISSUE, json!({}));
    job.reopened(|v| assert_eq!(super::super::fixture_fixed_saved::strip(v), 2, "A and B stated it"));
    let found = job.found();
    assert!(found.len() == 1 && found[0].0.contains("P1"), "{found:?}");
    let why = job.post("Fanuc").expect_err("a rotary that states nothing is read as a head");
    for text in [&found[0].1, &why] {
        assert!(text.contains("load the machine again") && !text.contains("clearance height"), "{text}");
    }
}

/// A machine that states one rotary of the pair only: up is not known, so the job
/// is held, also where the way up is clear. A larger clearance height does not
/// help there, so the text must not ask for one.
#[test]
fn a_way_up_that_cannot_be_judged_does_not_ask_for_a_larger_clearance() {
    for (tag, more) in [("half", json!({})), ("half_clear", over_stock(ISSUE, 15.0))] {
        let mut job = Job::issue(tag, ISSUE, more);
        job.reopened(|v| assert_eq!(each(v, &mut |m| named(m, "B") && m.remove("turns_part").is_some()), 1, "B stated it"));
        let found = job.found();
        assert!(found.len() == 1 && found[0].0.contains("P1"), "{tag}: {found:?}");
        let why = job.post("Fanuc").expect_err("up is not known");
        assert!(found[0].1.contains("cannot be judged"), "{tag}: {found:?}");
        // The post stops at the fixture law first: it cannot read the table for the
        // same reason, and asks for the same repair.
        for text in [&found[0].1, &why] {
            assert!(text.contains("load the machine again") && !text.contains("raise the clearance"), "{tag}: {text}");
        }
    }
}

/// A slot at B `b_deg` in the bottom of a cube of 40 mm, with its clearance `clear` mm under it.
fn from_below(tag: &str, b_deg: f64, clear: f64) -> Job {
    let mut job = Job { dir: tmp_dir(&format!("tilted_way_out_{tag}")), c: Client::new() };
    let mch = job.dir.join("head.mch");
    let mut m: Value = serde_json::from_str(include_str!("../../../../assets/machines/tilthead.mch")).expect("mch");
    // The built-in head goes to 120 degrees.
    let wider = each(&mut m, &mut |m| {
        let mine = m.get("max").and_then(Value::as_f64) == Some(120.0);
        if mine {
            (m["min"], m["max"]) = (json!(-185.0), json!(185.0));
        }
        mine
    });
    assert_eq!(wider, 2, "the travels of A and B");
    std::fs::write(&mch, m.to_string()).expect("write mch");
    job.c.ok("load_machine", json!({ "path": mch.display().to_string() }));
    job.c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 40.0 }, "origin": [0.0, 0.0, 0.0] }));
    job.tool("T16");
    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let params = json!({
        "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": b_deg, "origin": [0.0, 0.0, 0.0] },
        "a": [-8.0, 0.0], "b": [8.0, 0.0], "width": 17.0, "stepdown": 2.0,
        "top_z": at(4.0), "bottom_z": at(-2.0), "clearance_z": at(clear), "retract_z": at(clear)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T16", "name": "U1", "source": "stock", "params": params }));
    job.c.ok("generate", json!({ "name": "U1" }));
    job
}

/// With the head almost straight below, a larger clearance height only goes down: the
/// text does not ask for one, and the job with a larger one is held too.
#[test]
fn near_180_degrees_the_text_does_not_ask_for_a_larger_clearance() {
    for (tag, clear) in [("below", 15.0), ("below_far", 80.0)] {
        let found = from_below(tag, 175.0, clear).found();
        assert!(found.len() == 1 && found[0].1.contains("end the operation at a smaller head angle"), "{tag}: {found:?}");
        assert!(!found[0].1.contains("raise the clearance"), "{tag}: {found:?}");
    }
    // At 140 degrees the tool goes out from under the cube, and the text says so.
    let found = from_below("below_140", 140.0, 15.0).found();
    assert!(found.len() == 1 && found[0].1.contains("raise the clearance height"), "{found:?}");
    assert_eq!(from_below("below_140_far", 140.0, 80.0).found(), Vec::new(), "the way round works");
}
