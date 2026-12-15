//! #3568: the Multi-Axis Deburr's `Axis4` turns about the mounted
//! machine's own tilting rotary, not a fixed A about X. A head that
//! tilts only B posts B and never A; a machine that states no tilting
//! rotary is refused by name at generate, and `Axis5` is not judged
//! by the Axis4 law.
//! Provenance: our own tests over the MCP surface of the Multi-Axis
//! Deburr generate arm (`multiaxis_deburr_op::axis4_rotary`); axis
//! lettering per RS-274 / ISO 6983 convention.

use super::Client;
use camcraft_app::geometry::{cube, Point3};
use serde_json::json;

/// A mill whose head tilts on one rotary `name` about `axis`.
fn machine(dir: &std::path::Path, name: &str, axis: [f64; 3]) -> String {
    let mch = json!({
        "general": { "model": format!("ONE-ROTARY {name}"), "vendor": "Camcraft", "kind": "mill" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "parts": [
                { "id": "base", "name": "table", "type": "table", "parts": [
                    { "id": "crl", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
                        { "id": "sld", "name": "Y", "type": "linear", "travel": { "min": -500.0, "max": 500.0 } }
                    ] },
                    { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "safe_retract": 0.0, "parts": [
                        { "id": "rot", "name": name, "type": "rotary", "axis": axis,
                          "travel": { "min": -120.0, "max": 120.0 }, "parts": [
                            { "id": "hed", "name": "head", "type": "head",
                              "spindle": { "min_speed": 50.0, "max_speed": 15000.0, "power": 15.0 } }
                        ] }
                    ] }
                ] }
            ] } }
    });
    let path = dir.join(format!("{name}.mch"));
    std::fs::write(&path, mch.to_string()).expect("write machine");
    path.display().to_string()
}

/// A 40 x 40 x 10 brick, stock from the model, a 60-degree chamfer
/// mill and one Multi-Axis Deburr in `mode` (a 45-degree tilt cap).
fn job(dir: &std::path::Path, mode: &str) -> Client {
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
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "CM-0600-90" }));
    c.ok("set_tool_cutter_params", json!({ "tool": "CM-0600-90", "params": { "tip_angle": 60.0 } }));
    c.ok("add_operation", json!({ "kind": "multi_axis_deburr", "tool": "CM-0600-90", "name": "M1", "source": "part" }));
    c.ok("edit_operation", json!({ "name": "M1", "params": {
        "clearance_z": 35.0, "top_z": 10.0, "bottom_z": 1.0, "max_tilt_deg": 45.0, "axis_mode": mode } }));
    c
}

fn word(line: &str, letter: char) -> Option<f64> {
    line.split_whitespace().find_map(|w| w.strip_prefix(letter)?.parse::<f64>().ok())
}

#[test]
fn axis4_on_a_b_head_turns_b_and_never_a() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = job(dir.path(), "axis4");
    c.ok("load_machine", json!({ "path": machine(dir.path(), "B", [0.0, 1.0, 0.0]) }));
    c.ok("generate", json!({ "name": "M1" }));
    let out = dir.path().join("out.nc");
    c.ok("post", json!({ "output": out.display().to_string() }));
    let nc = std::fs::read_to_string(&out).expect("the NC file is written");
    assert!(nc.lines().any(|l| word(l, 'B').is_some_and(|v| v.abs() > 1e-6)), "the 4-axis ride turns B:\n{nc}");
    assert!(!nc.lines().any(|l| word(l, 'A').is_some_and(|v| v.abs() > 1e-6)), "the 4-axis ride never turns A:\n{nc}");
}

#[test]
fn axis4_on_a_machine_without_a_tilting_rotary_is_refused_by_name() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = job(dir.path(), "axis4");
    c.ok("load_machine", json!({ "path": machine(dir.path(), "C", [0.0, 0.0, 1.0]) }));
    let why = c.refused("generate", json!({ "name": "M1" }));
    assert!(why.contains("Axis4") && why.contains("no rotary that tilts the tool axis") && why.contains("C (0.000, 0.000, 1.000)"), "{why}");
}

#[test]
fn axis5_is_not_judged_by_the_axis4_rotary_law() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = job(dir.path(), "axis5");
    c.ok("load_machine", json!({ "path": machine(dir.path(), "C", [0.0, 0.0, 1.0]) }));
    let (_, body) = c.call("generate", json!({ "name": "M1" }));
    assert!(!body.to_string().contains("no rotary that tilts the tool axis"), "{body}");
}
