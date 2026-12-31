//! #9702: a clamp that stands still beside a bar that a tilting head cuts
//! about X, in a saved job whose machine does not state what its rotaries
//! turn (`turns_part` missing, as in a job saved before #804). Only a
//! positive proof that a rotary turns the part acquits the clamp, so each
//! of the three readers names the strike - the live findings, the
//! clearance report, the operation's own warnings - and the post writes no
//! file. The same job with a clear clamp posts. Rotary Guided, the fifth
//! rotary kind, is read the same way.
//! Provenance: our own MCP contract; the bars and boxes are ours.
//!
//! Gate map: covers app::fixture (fixed_rotary_axis_of), app::fixture_struck,
//! app::fixture_clearance, app::operation (generate, job), app::project.

use super::super::{tmp_dir, Client};
use super::fixture_fixed::{tilting_bar_clamp_job, write_box};
use serde_json::{json, Value};
use std::path::Path;

const HEAD: &str = "Tilt-head 5-axis";
/// Beside the bar, in the shank of a tool that leans to it.
const STRUCK: ([f64; 3], [f64; 3]) = ([-15.0, 25.0, -10.0], [15.0, 40.0, 25.0]);
/// Past the whole tool in each pose of the job.
const CLEAR: ([f64; 3], [f64; 3]) = ([90.0, 90.0, -30.0], [110.0, 110.0, 20.0]);

/// Takes `turns_part` from each axis of the saved file; how many had it.
pub(super) fn strip(v: &mut Value) -> usize {
    match v {
        Value::Object(m) => usize::from(m.remove("turns_part").is_some()) + m.values_mut().map(strip).sum::<usize>(),
        Value::Array(a) => a.iter_mut().map(strip).sum(),
        _ => 0,
    }
}

/// The upper side of the bar only: each pose is in the travel of the head.
fn upper_side(dir: &Path, clamp: ([f64; 3], [f64; 3])) -> Client {
    let mut c = tilting_bar_clamp_job(dir, HEAD, clamp, true, "rotary_parallel");
    c.ok("edit_operation", json!({ "name": "R1", "params": {
        "top_z": { "reference": "fixed", "offset": 11.0 },
        "bottom_z": { "reference": "fixed", "offset": 2.0 }
    } }));
    c.ok("generate", json!({ "name": "R1" }));
    c
}

/// Saves the job, takes `turns_part` out of the file, opens and generates it.
fn reopened_unstated(c: &mut Client, dir: &Path) {
    let file = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("saved")).expect("JSON");
    assert_eq!(strip(&mut v), 2, "the A and the B of the head stated it");
    let old = dir.join("old.camproj");
    std::fs::write(&old, v.to_string()).expect("write the old job");
    c.ok("open_project", json!({ "path": old.display().to_string() }));
    c.ok("generate", json!({ "name": "R1" }));
}

fn findings(c: &mut Client) -> usize {
    let f = c.ok("get_fixture_findings", json!({}));
    assert_eq!(f["judged"], json!(true), "{f}");
    f["findings"].as_array().expect("findings").len()
}

/// The three readers and the post on a clamp that is struck; the number of findings.
fn assert_struck(c: &mut Client, dir: &Path, what: &str) -> usize {
    let n = findings(c);
    assert!(n > 0, "{what}: the shank is in the clamp");
    let report = c.ok("get_fixture_clearance", json!({}));
    assert_eq!(report["status"], json!("collision"), "{what}: {report}");
    let job = c.ok("get_job", json!({}));
    let op = &job["operations"][0];
    assert!(op["blocking"].as_u64().is_some_and(|b| b >= 1), "{what}: the operation's own warnings: {op}");
    assert_eq!(op["status"], json!("unsafe"), "{what}: {op}");
    let nc = dir.join("struck.nc");
    let why = c.refused("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(why.contains("strikes a fixture"), "{what}: {why}");
    assert!(!nc.exists(), "{what}: a refused post writes nothing");
    n
}

#[test]
fn a_saved_job_that_does_not_state_what_its_rotaries_turn_reads_the_fixed_clamp() {
    let dir = tmp_dir("fixture_fixed_saved_struck");
    let mut c = upper_side(&dir, STRUCK);
    let stated = assert_struck(&mut c, &dir, "stated");
    reopened_unstated(&mut c, &dir);
    let unstated = assert_struck(&mut c, &dir, "unstated");
    assert_eq!(unstated, stated, "the missing value reads as a head");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The control: a missing value alone refuses nothing.
#[test]
fn the_same_saved_job_with_a_clear_clamp_posts() {
    let dir = tmp_dir("fixture_fixed_saved_clear");
    let mut c = upper_side(&dir, CLEAR);
    reopened_unstated(&mut c, &dir);
    assert_eq!(findings(&mut c), 0, "the clamp is clear");
    let nc = dir.join("clear.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(nc.exists(), "a clear job posts");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rotary_guided_on_a_tilting_head_reads_the_fixed_clamp() {
    let dir = tmp_dir("fixture_fixed_saved_guided");
    super::write_bar_stl(&dir.join("bar.stl"));
    write_box(&dir.join("clamp.stl"), STRUCK.0, STRUCK.1);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": HEAD }));
    c.ok("import_model", json!({ "path": dir.join("bar.stl").display().to_string() }));
    c.ok("fit_stock", json!({ "margin": 0.0 }));
    c.ok("import_model", json!({ "path": dir.join("clamp.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "clamp" }));
    c.ok("set_fixture_fixed", json!({ "name": "clamp", "fixed": true }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    c.ok("add_operation", json!({ "kind": "rotary_guided", "tool": "BN-0600", "name": "G1", "source": "bar", "params": {
        "stepover": 2.0, "tolerance": 0.1, "axial_window": [-10.0, 10.0], "stated_axis": [1.0, 0.0, 0.0]
    } }));
    let f = c.ok("list_features", json!({ "model": "bar", "kinds": ["chains"], "limit": 500 }));
    let picks: Vec<Value> = f["chains"]
        .as_array()
        .expect("chains")
        .iter()
        .filter(|ch| super::on_corner(&ch["start"]) && super::on_corner(&ch["end"]))
        .map(|ch| json!({ "model": "bar", "id": ch["id"] }))
        .collect();
    c.ok("set_operation_geometry", json!({ "operation": "G1", "picks": picks }));
    c.ok("generate", json!({ "name": "G1" }));
    assert_struck(&mut c, &dir, "rotary_guided");
    let _ = std::fs::remove_dir_all(&dir);
}
