//! #7025: `get_fixture_findings` names the spindle housing check that it
//! did not run, with its operations, also when every other check is
//! clear - the gap that `verify` names in its not-judged line (#5775).
//! A machine that states its spindle body has no such gap. `ok` keeps
//! its meaning; `complete` says whether the walk left anything unsaid.
//!
//! Provenance: our own tests over our own MCP tools; the part, the
//! stock and the spindle body sizes are written by the test.

use super::Client;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const PICOMAX: &str = "Fehlmann Picomax 55 (iTNC 530)";
const OP: &str = "Face top";

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-mcp-vise-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

/// A box `dx` x `dy` x `dz` as ASCII STL, centred in X and Y, z from 0.
fn write_box(path: &Path, (dx, dy, dz): (f64, f64, f64)) {
    let v = |i: usize| -> [f64; 3] {
        [
            if i & 1 == 0 { -dx / 2.0 } else { dx / 2.0 },
            if i & 2 == 0 { -dy / 2.0 } else { dy / 2.0 },
            if i & 4 == 0 { 0.0 } else { dz },
        ]
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut s = String::from("solid part\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for i in tri {
                let p = v(i);
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid part\n");
    std::fs::write(path, s).expect("write stl");
}

/// The PICOMAX machine file with the spindle body sizes in `body` (JSON
/// members, each with a leading comma).
fn picomax_with_housing(dir: &Path, body: &str) -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/fehlmann-picomax55.mch");
    let text = std::fs::read_to_string(src).expect("read the built-in machine file");
    let spindle = "\"rigid_tapping\": true }";
    assert_eq!(text.matches(spindle).count(), 1, "one spindle entry to extend");
    let text = text.replace(spindle, &format!("\"rigid_tapping\": true{body} }}"));
    let path = dir.join("picomax-housing.mch");
    std::fs::write(&path, text).expect("write mch");
    path.display().to_string()
}

/// The issue's trial, with the workholding clear of the path: a clamp
/// block beside the stock, one Face op generated, on the machine that
/// `machine` loads (a fitted vise is struck by the shank of this small
/// tool, and a hit is not what these tests pin).
fn face_beside_a_clamp(tag: &str, machine: Value) -> Client {
    let dir = tmp_dir(tag);
    let part = dir.join("part.stl");
    write_box(&part, (40.0, 30.0, 15.0));
    let clamp = dir.join("clamp.stl");
    write_box(&clamp, (20.0, 20.0, 10.0));
    let mut c = Client::new();
    let machine = match machine {
        Value::String(path) => json!({ "path": path }),
        _ => json!({ "builtin": PICOMAX }),
    };
    c.ok("load_machine", machine);
    c.ok("import_model", json!({ "path": part.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("import_model", json!({ "path": clamp.display().to_string() }));
    c.ok("add_fixture", json!({ "model": "clamp" }));
    c.ok("move_fixture", json!({ "name": "clamp", "position": [100.0, 0.0, 0.0] }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "name": OP, "tool": "EM-0400-2FL" }));
    c.ok("generate", json!({}));
    c
}

#[test]
fn fixture_findings_name_the_spindle_housing_check_that_did_not_run() {
    let mut c = face_beside_a_clamp("no-housing", Value::Null);
    let f = c.ok("get_fixture_findings", json!({}));
    // Every check that ran is clear, as the issue saw it.
    assert_eq!(f["judged"], json!(true), "{f}");
    assert_eq!(f["ok"], json!(true), "{f}");
    assert_eq!(f["findings"], json!([]), "{f}");
    assert_eq!(f["unjudged"], json!([]), "whole ops skipped keep their own list: {f}");
    // The housing was not checked: said by name, with the op.
    assert_eq!(
        f["not_checked"],
        json!([{
            "check": "spindle housing",
            "reason": format!("machine '{PICOMAX}' states no spindle body diameter and length"),
            "operations": [OP],
        }]),
        "{f}"
    );
    assert_eq!(f["complete"], json!(false), "{f}");
    // verify names the same gap; its verdict is unchanged.
    let v = c.ok("verify", json!({}));
    let line = v["gate"]["not_judged"].as_str().unwrap_or_default();
    assert!(line.contains("spindle housing not checked against the workholding"), "{v}");
    assert!(line.contains(&format!("machine '{PICOMAX}' states no spindle body diameter and length ({OP})")), "{v}");
}

#[test]
fn a_stated_spindle_body_leaves_no_housing_check_unsaid() {
    let path = picomax_with_housing(&tmp_dir("housing-mch"), ", \"body_diameter\": 60, \"body_length\": 40");
    let mut c = face_beside_a_clamp("housing", Value::String(path));
    let f = c.ok("get_fixture_findings", json!({}));
    assert_eq!(f["judged"], json!(true), "{f}");
    assert_eq!(f["not_checked"], json!([]), "{f}");
    assert_eq!(f["complete"], json!(true), "{f}");
    let v = c.ok("verify", json!({}));
    let line = v["gate"]["not_judged"].as_str().unwrap_or_default();
    assert!(!line.contains("spindle housing"), "{v}");
}

#[test]
fn a_spindle_body_with_one_size_is_not_checked_and_the_missing_size_is_named() {
    let path = picomax_with_housing(&tmp_dir("half-housing-mch"), ", \"body_diameter\": 60");
    let mut c = face_beside_a_clamp("half-housing", Value::String(path));
    let f = c.ok("get_fixture_findings", json!({}));
    assert_eq!(
        f["not_checked"],
        json!([{
            "check": "spindle housing",
            "reason": format!("machine '{PICOMAX}' states no spindle body length"),
            "operations": [OP],
        }]),
        "{f}"
    );
    assert_eq!(f["complete"], json!(false), "{f}");
}

#[test]
fn the_tool_description_says_what_ok_covers_and_where_the_whole_scope_is() {
    let mut c = Client::new();
    let tools = c.request("tools/list", json!({}));
    let desc = tools["result"]["tools"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == json!("get_fixture_findings")))
        .and_then(|t| t["description"].as_str())
        .unwrap_or_default()
        .to_owned();
    for want in [
        "ok covers only the checks that ran (no hit, no unjudged operation)",
        "not_checked names each check that did not run, with its operations",
        "or no machine is mounted",
        "complete is true only when judged and not_checked is empty: read complete for the whole scope",
    ] {
        assert!(desc.contains(want), "missing {want:?} in: {desc}");
    }
}
