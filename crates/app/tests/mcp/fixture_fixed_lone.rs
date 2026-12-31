//! #9833: a clamp that stands still on a machine with one rotary table only,
//! under a 3+2 operation, over MCP. The table turns the part, the tool stands
//! upright, and the clamp is judged at the posted table angle: a struck clamp
//! is a finding and the post writes no file, and a clear clamp posts.
//! Provenance: our own MCP contract; the machines are the shipped files and
//! our own variant of one, the clamp is a box that this test writes.
//!
//! Gate map: covers app::fixture_lone_table, app::fixture,
//! app::fixture_struck, app::fixture_clearance, app::fixture_clearance_gate,
//! app::posting (fixture gate), sim::verify::workholding.

use super::super::{tmp_dir, Client};
use super::fixture_fixed::write_box;
use serde_json::{json, Value};
use std::path::Path;

/// The shipped tilting head with its two head rotaries taken out and one
/// table rotary `letter` put under the part.
fn write_lone(path: &Path, letter: &str) {
    let mut m: Value = serde_json::from_str(include_str!("../../../../assets/machines/tilthead.mch")).expect("mch");
    let parts = &mut m["kinematics"]["default"]["parts"][0]["parts"];
    let head = parts[1]["parts"][0]["parts"][0]["parts"][0].take();
    assert!(head.is_object(), "the head under the two rotaries");
    parts[1]["parts"] = json!([head]);
    let axis = if letter == "A" { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    parts[0]["parts"][0]["parts"] = json!([{
        "id": "tab", "name": letter, "type": "rotary", "axis": axis,
        "travel": { "min": -360.0, "max": 360.0 }, "resolution": 0.001, "nose_to_axis": 500.0, "axis_to_table": 200.0
    }]);
    m["general"]["model"] = json!("LONE TABLE");
    std::fs::write(path, m.to_string()).expect("write mch");
}

type Clamp = ([f64; 3], [f64; 3]);

/// A round bar on the line of the table `letter`, a face at 90 degrees of
/// it, and one clamp that stands still. `builtin`: a shipped machine, with
/// the WCS origin on its line.
fn job(dir: &Path, builtin: Option<&str>, letter: &str, clamp: Clamp) -> Client {
    write_box(&dir.join("clamp.stl"), clamp.0, clamp.1);
    let mut c = Client::new();
    let mch = dir.join("lone.mch");
    let machine = match builtin {
        Some(name) => json!({ "builtin": name }),
        None => {
            write_lone(&mch, letter);
            json!({ "path": mch.display().to_string() })
        }
    };
    c.ok("load_machine", machine);
    let (turn, tilt, off) = if letter == "A" {
        (json!({ "pitch": 90.0 }), json!({ "a_deg": 90.0, "b_deg": 0.0, "origin": [15.0, 0.0, 0.0] }), [5.0, 0.0, 10.0])
    } else {
        (json!({ "roll": -90.0 }), json!({ "a_deg": 0.0, "b_deg": 90.0, "origin": [0.0, 15.0, 0.0] }), [0.0, 5.0, 10.0])
    };
    c.ok("set_stock", json!({ "cylinder": { "diameter": 22.0, "height": 30.0 }, "angles_deg": turn, "origin": [0.0, 0.0, 0.0] }));
    c.ok("add_setup", json!({ "name": "Setup1" }));
    let pivot = if builtin.is_some() { [0.0; 3] } else { off };
    c.ok("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": pivot }));
    c.ok("import_model", json!({ "path": dir.join("clamp.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "clamp" }));
    c.ok("set_fixture_fixed", json!({ "name": "clamp", "fixed": true }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL", "name": "T1" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "F1", "source": "stock" }));
    c.ok("edit_operation", json!({ "name": "F1", "params": {
        "tilt": tilt, "clearance_z": { "reference": "top_of_stock", "offset": 60.0 }
    } }));
    c.ok("generate", json!({}));
    c
}

/// The clamp is a finding, and the post is refused for it with no file.
fn struck(what: &str, builtin: Option<&str>, letter: &str, post: &str, clamp: Clamp) {
    let dir = tmp_dir(&format!("lone_struck_{}", what.replace(' ', "_")));
    let mut c = job(&dir, builtin, letter, clamp);
    let f = c.ok("get_fixture_findings", json!({}));
    // A row names the operation and the part of the tool. The post names the clamp.
    let rows = f["findings"].as_array().expect("rows");
    assert!(!rows.is_empty() && rows.iter().all(|r| r["kind"] == json!("fixture_hit")), "{what}: {f}");
    let nc = dir.join("out.nc");
    let (err, why) = c.call("post", json!({ "output": nc.display().to_string(), "post": post }));
    let why = why.to_string();
    assert!(err && why.contains("fixture") && why.contains("(clamp"), "{what}: {why}");
    assert!(!nc.exists(), "{what}: a refused post writes nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

fn clear(what: &str, builtin: Option<&str>, post: &str, clamp: Clamp) {
    let dir = tmp_dir(&format!("lone_clear_{}", what.replace(' ', "_")));
    let mut c = job(&dir, builtin, "A", clamp);
    let f = c.ok("get_fixture_findings", json!({}));
    assert_eq!(f["findings"], json!([]), "{what}: {f}");
    let r = c.ok("get_fixture_clearance", json!({}));
    assert_eq!(r["status"], json!("pass"), "{what}: {r}");
    let nc = dir.join("out.nc");
    let (err, why) = c.call("post", json!({ "output": nc.display().to_string(), "post": post }));
    assert!(!err, "{what}: {why}");
    let g = std::fs::read_to_string(&nc).expect("nc");
    assert!(g.contains("A90"), "{what}: the table turns:\n{g}");
    let _ = std::fs::remove_dir_all(&dir);
}

const LINUXCNC: Option<&str> = Some("LinuxCNC 4-axis");
/// 1.8 mm on the shank at A90, and 14 mm off the tool in the frame of the part.
const STRUCK: Clamp = ([35.2, 0.0, -40.0], [60.0, 14.0, 20.0]);
const CLEAR: Clamp = ([45.0, 0.0, -40.0], [60.0, 14.0, 20.0]);

#[test]
fn a_clamp_in_the_way_of_a_lone_a_table_job_is_a_finding_and_does_not_post() {
    struck("issue machine", None, "A", "Fanuc", STRUCK);
    struck("LinuxCNC 4-axis", LINUXCNC, "A", "LinuxCNC", STRUCK);
}

#[test]
fn a_clear_clamp_beside_a_lone_a_table_posts() {
    clear("issue machine", None, "Fanuc", CLEAR);
    clear("LinuxCNC 4-axis", LINUXCNC, "LinuxCNC", CLEAR);
}

/// At B90 the tool stands over X-2 to X-18. In the frame of the part it lies
/// along +X, off this clamp.
#[test]
fn a_clamp_in_the_way_of_a_lone_b_table_job_does_not_post() {
    struck("B table", None, "B", "Fanuc", ([-14.0, 35.2, -40.0], [0.0, 60.0, 20.0]));
}

/// The clearance report does not say 11 mm of a clamp that the tool strikes.
#[test]
fn the_clearance_report_reads_the_turned_pose() {
    let dir = tmp_dir("lone_report");
    let mut c = job(&dir, None, "A", STRUCK);
    let r = c.ok("get_fixture_clearance", json!({}));
    assert_ne!(r["status"], json!("pass"), "{r}");
    let _ = std::fs::remove_dir_all(&dir);
}
