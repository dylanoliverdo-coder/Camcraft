//! #5942: a Multi-Axis Deburr path that skipped edge stretches reads
//! `incomplete` with the count, in the `generate` answer and in
//! `get_job`; a complete path reads `ok` without the key. The count is
//! saved with the path, so a loaded project keeps it without a new
//! generation, and a path saved without the key loads as complete.
//! Provenance: our own tests of the Prime Directive's "incomplete" mark.
//!
//! Gate map (#5942): covers app::mcp (generate, get_job), app::script
//! (op_view, mark_incomplete), app::project (PathDto skipped),
//! app::operation (skipped_of).

#[path = "mcp_deburr_incomplete/dnt_status.rs"]
mod dnt_status;
#[path = "mcp_deburr_incomplete/refusal_precedence.rs"]
mod refusal_precedence;

use camcraft_app::geometry::{cube, Point3};
use camcraft_app::mcp::Server;
use camcraft_app::{model, operation, project, world};

use serde_json::{json, Value};
use std::path::PathBuf;

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn ok(&mut self, name: &str, args: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
        assert!(result.is_object() && result["isError"] != json!(true), "{name} refused: {reply}");
        result["structuredContent"].clone()
    }
}

/// A 40 x 40 x 10 brick, a stock box, the 90-degree chamfer mill and a
/// Multi-Axis Deburr "M1" with the axis mode `mode` and a 45-deg cap
/// (Unreachable edges stays at its default, Skip with note).
fn generated(tag: &str, mode: &str) -> (Client, PathBuf, Value) {
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-mcp-deburr-incomplete-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut s = String::from("solid part\n");
    for t in cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0)).facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid part\n");
    let stl = dir.join("part.stl");
    std::fs::write(&stl, s).expect("write stl");

    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "CM-0600-90" }));
    c.ok("add_operation", json!({ "kind": "multi_axis_deburr", "tool": "CM-0600-90", "name": "M1", "source": "part" }));
    c.ok("edit_operation", json!({ "name": "M1", "params": {
        "axis_mode": mode, "max_tilt_deg": 45.0, "bottom_z": 1.0,
    } }));
    let made = c.ok("generate", json!({ "name": "M1" }));
    (c, dir, made)
}

fn row<'a>(answer: &'a Value, list: &str) -> &'a Value {
    answer[list]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["key"] == json!("M1") || o["name"] == json!("M1")))
        .unwrap_or_else(|| panic!("no M1 row in {list}: {answer}"))
}

/// Save the job and load it into a fresh world: the status and the count
/// of the loaded path, without a new generation.
fn reloaded(c: &mut Client, dir: &std::path::Path) -> (operation::OpStatus, u32, String) {
    let saved = dir.join("job.camcraft");
    c.ok("save_project", json!({ "path": saved.display().to_string() }));
    let text = std::fs::read_to_string(&saved).expect("the saved file");
    let w = world::new_world();
    project::load(&w, &saved).expect("load the saved job");
    let e = model::find_by_name(&w, "M1").expect("the operation");
    (operation::status_of(&w, &e), operation::skipped_of(&w, &e), text)
}

#[test]
fn a_path_with_skipped_stretches_reads_incomplete_with_the_count() {
    // Axis4 has no rotary-plane pose for the four vertical corners.
    let (mut c, dir, made) = generated("skip", "axis4");
    let r = row(&made, "generated");
    assert_eq!(r["status"], json!("incomplete"), "{made}");
    let n = r["skipped"].as_u64().expect("the count of skipped stretches");
    assert!(n > 0, "{made}");
    let job = c.ok("get_job", json!({}));
    let j = row(&job, "operations");
    assert_eq!((&j["status"], &j["skipped"]), (&json!("incomplete"), &json!(n)), "{job}");
    // The path is correct: verify does not gate on the mark.
    let v = c.ok("verify", json!({ "name": "M1" }));
    assert_eq!(row(&v, "operations")["status"], json!("incomplete"), "{v}");

    let (status, skipped, _) = reloaded(&mut c, &dir);
    assert_eq!(status, operation::OpStatus::Ok, "the loaded path is current");
    assert_eq!(u64::from(skipped), n, "the loaded path keeps the count");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_complete_path_reads_ok_without_the_count() {
    let (mut c, dir, made) = generated("whole", "axis5");
    let r = row(&made, "generated");
    assert_eq!(r["status"], json!("ok"), "{made}");
    assert!(r.get("skipped").is_none(), "{made}");
    let job = c.ok("get_job", json!({}));
    assert!(row(&job, "operations").get("skipped").is_none(), "{job}");

    // A path without skipped stretches saves no key, and a file without
    // the key (every file before #5942) loads as a complete path.
    let (status, skipped, text) = reloaded(&mut c, &dir);
    assert!(!text.contains("\"skipped\""), "no key for a complete path");
    assert_eq!((status, skipped), (operation::OpStatus::Ok, 0));
    let _ = std::fs::remove_dir_all(dir);
}
