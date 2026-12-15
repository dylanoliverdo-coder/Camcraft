//! The Multi-Axis Deburr keeps the posed tool off physical obstacles (#5810):
//! a fixture beside a corner, a clamp it tilts around, and `Machine/Table`.
//! Provenance: our own synthetic box parts and fixtures.

use super::Client;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::mcp::Server;
use serde_json::json;

#[test]
fn multiaxis_deburr_treats_fixture_beside_corner_as_obstacle() {
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-mcp-ma-deburr-fixture-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    let write_box = |name: &str, lo: Point3, hi: Point3| {
        let mut s = format!("solid {name}\n");
        for t in cube(lo, hi).facets.iter() {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for p in [t.a, t.b, t.c] {
                s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
            }
            s.push_str("  endloop\n endfacet\n");
        }
        s.push_str(&format!("endsolid {name}\n"));
        let p = dir.join(format!("{name}.stl"));
        std::fs::write(&p, s).expect("write stl");
        p
    };

    let block_stl = write_box("block", Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 40.0, 20.0));
    let c_off = 48.0 / std::f64::consts::SQRT_2;
    let post_stl = write_box(
        "post",
        Point3::new(60.0 + c_off - 4.0, -c_off - 4.0, 0.0),
        Point3::new(60.0 + c_off + 4.0, -c_off + 4.0, 80.0),
    );

    let mut cl = Client { server: Server::new(), next: 1 };
    cl.ok("import_model", json!({ "path": block_stl.display().to_string(), "name": "block" }));
    cl.ok("set_stock", json!({ "from_model": "block" }));
    cl.ok("load_machine", json!({ "builtin": "Tilt-head 5-axis" }));
    cl.ok("add_tool", json!({ "catalog": "CM-0600-90", "name": "CM6", "holder": "none" }));
    cl.ok("add_operation", json!({
        "kind": "multi_axis_deburr",
        "name": "Deburr",
        "tool": "CM6",
        "source": "block",
        "params": {
            "width": std::f64::consts::SQRT_2,
            "clearance_z": { "reference": "top_of_stock", "offset": 70.0 },
            "axis_mode": "axis5",
            "max_tilt_deg": 85.0
        }
    }));

    let feats = cl.ok("list_features", json!({ "model": "block", "kinds": ["chains"] }));
    let corner = feats["chains"]
        .as_array()
        .expect("chains")
        .iter()
        .find(|ch| {
            let b = &ch["bounds"];
            (b["min"][0].as_f64().unwrap() - 60.0).abs() < 1e-6
                && b["min"][1].as_f64().unwrap().abs() < 1e-6
                && b["min"][2].as_f64().unwrap().abs() < 1e-6
                && (b["max"][0].as_f64().unwrap() - 60.0).abs() < 1e-6
                && b["max"][1].as_f64().unwrap().abs() < 1e-6
                && (b["max"][2].as_f64().unwrap() - 20.0).abs() < 1e-6
        })
        .expect("corner chain")["id"]
        .as_str()
        .expect("corner id")
        .to_owned();
    cl.ok("set_operation_geometry", json!({
        "operation": "Deburr",
        "picks": [{ "model": "block", "id": corner }]
    }));

    // Run 1: without fixture, generates and verifies clean.
    cl.ok("generate", json!({ "name": "Deburr" }));
    let v1 = cl.ok("verify", json!({ "name": "Deburr" }));
    assert_eq!(v1["ok"], json!(true), "baseline without fixture passes: {v1}");

    // Run 2: add post fixture beside the corner.
    cl.ok("import_model", json!({ "path": post_stl.display().to_string(), "name": "post" }));
    cl.ok("add_fixture", json!({ "model": "post" }));
    let (err, gen2) = cl.call("generate", json!({ "name": "Deburr" }));
    if err {
        let msg = gen2.as_str().unwrap_or_default();
        assert!(
            msg.contains("post"),
            "refusal should name the blocking fixture: {msg}"
        );
    } else {
        let ff = cl.ok("get_fixture_findings", json!({}));
        let v2 = cl.ok("verify", json!({ "name": "Deburr" }));
        assert_eq!(v2["ok"], json!(true), "generated path must not collide with fixture (findings={ff}): {v2}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn multiaxis_deburr_tilts_around_fixture_and_verifies_clean() {
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-mcp-ma-deburr-dodge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    let write_box = |name: &str, lo: Point3, hi: Point3| {
        let mut s = format!("solid {name}\n");
        for t in cube(lo, hi).facets.iter() {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for p in [t.a, t.b, t.c] {
                s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
            }
            s.push_str("  endloop\n endfacet\n");
        }
        s.push_str(&format!("endsolid {name}\n"));
        let p = dir.join(format!("{name}.stl"));
        std::fs::write(&p, s).expect("write stl");
        p
    };

    let block_stl = write_box("block", Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 40.0, 20.0));
    let clamp_stl = write_box("front_clamp", Point3::new(28.0, -14.0, 0.0), Point3::new(32.0, -10.0, 80.0));

    let mut cl = Client { server: Server::new(), next: 1 };
    cl.ok("import_model", json!({ "path": block_stl.display().to_string(), "name": "block" }));
    cl.ok("import_model", json!({ "path": clamp_stl.display().to_string(), "name": "front_clamp" }));
    cl.ok("add_fixture", json!({ "model": "front_clamp" }));
    cl.ok("set_stock", json!({ "from_model": "block" }));
    cl.ok("load_machine", json!({ "builtin": "Tilt-head 5-axis" }));
    cl.ok("add_tool", json!({ "catalog": "CM-0600-90", "name": "CM6", "holder": "none" }));
    cl.ok("add_operation", json!({
        "kind": "multi_axis_deburr",
        "name": "Deburr",
        "tool": "CM6",
        "source": "block",
        "params": {
            "width": 0.5,
            "clearance_z": { "reference": "top_of_stock", "offset": 70.0 },
            "axis_mode": "axis5",
            "max_tilt_deg": 60.0
        }
    }));

    let feats = cl.ok("list_features", json!({ "model": "block", "kinds": ["chains"] }));
    let front_edge = feats["chains"]
        .as_array()
        .expect("chains")
        .iter()
        .find(|ch| {
            let b = &ch["bounds"];
            b["min"][0].as_f64().unwrap().abs() < 1e-6
                && b["min"][1].as_f64().unwrap().abs() < 1e-6
                && (b["min"][2].as_f64().unwrap() - 20.0).abs() < 1e-6
                && (b["max"][0].as_f64().unwrap() - 60.0).abs() < 1e-6
                && b["max"][1].as_f64().unwrap().abs() < 1e-6
                && (b["max"][2].as_f64().unwrap() - 20.0).abs() < 1e-6
        })
        .expect("top-front chain")["id"]
        .as_str()
        .expect("front chain id")
        .to_owned();
    cl.ok("set_operation_geometry", json!({
        "operation": "Deburr",
        "picks": [{ "model": "block", "id": front_edge }]
    }));

    cl.ok("generate", json!({ "name": "Deburr" }));
    let ff = cl.ok("get_fixture_findings", json!({}));
    assert_eq!(ff["ok"], json!(true), "fixture gate should be clean: {ff}");
    assert_eq!(ff["findings"], json!([]), "no fixture findings expected: {ff}");
    let v = cl.ok("verify", json!({ "name": "Deburr" }));
    assert_eq!(v["ok"], json!(true), "tilted path avoids front_clamp and verifies clean: {v}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn multiaxis_deburr_refuses_table_collision_by_name() {
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-mcp-ma-deburr-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    let mut s = String::from("solid low_part\n");
    for t in cube(Point3::new(0.0, 0.0, -500.0), Point3::new(60.0, 40.0, -498.0)).facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid low_part\n");
    let stl = dir.join("low_part.stl");
    std::fs::write(&stl, s).expect("write stl");

    let mut cl = Client { server: Server::new(), next: 1 };
    cl.ok("import_model", json!({ "path": stl.display().to_string(), "name": "low_part" }));
    cl.ok("set_stock", json!({ "from_model": "low_part" }));
    cl.ok("load_machine", json!({ "builtin": "Tilt-head 5-axis" }));
    cl.ok("add_tool", json!({ "catalog": "CM-0600-90", "name": "CM6", "holder": "none" }));
    cl.ok("add_operation", json!({
        "kind": "multi_axis_deburr",
        "name": "Deburr",
        "tool": "CM6",
        "source": "low_part",
        "params": {
            "width": 2.0,
            "clearance_z": { "reference": "top_of_stock", "offset": 40.0 },
            "bottom_z": { "reference": "top_of_stock", "offset": -5.0 },
            "axis_mode": "axis5",
            "max_tilt_deg": 45.0
        }
    }));

    let feats = cl.ok("list_features", json!({ "model": "low_part", "kinds": ["chains"] }));
    let corner = feats["chains"]
        .as_array()
        .expect("chains")
        .iter()
        .find(|ch| {
            let b = &ch["bounds"];
            (b["min"][0].as_f64().unwrap() - 60.0).abs() < 1e-6
                && b["min"][1].as_f64().unwrap().abs() < 1e-6
                && (b["min"][2].as_f64().unwrap() + 500.0).abs() < 1e-6
                && (b["max"][0].as_f64().unwrap() - 60.0).abs() < 1e-6
                && b["max"][1].as_f64().unwrap().abs() < 1e-6
                && (b["max"][2].as_f64().unwrap() + 498.0).abs() < 1e-6
        })
        .expect("corner chain")["id"]
        .as_str()
        .expect("chain id")
        .to_owned();
    cl.ok("set_operation_geometry", json!({
        "operation": "Deburr",
        "picks": [{ "model": "low_part", "id": corner }]
    }));

    let msg = cl.refused("generate", json!({ "name": "Deburr" }));
    assert!(msg.contains("Machine/Table"), "refusal should name Machine/Table: {msg}");
    let _ = std::fs::remove_dir_all(dir);
}
