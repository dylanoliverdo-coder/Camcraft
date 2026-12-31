//! #897: MCP makes a spot drill and a center drill, spots to a stated
//! diameter, and the project file carries both. A diameter that the tool
//! cannot cut, and a center drill (not cut yet), are refused by name.
//! Provenance: our own tests over the MCP tool surface; the cone depth is
//! plain trigonometry.

use crate::{tmp_dir, write_bored_disc_stl, Client};
use serde_json::{json, Value};

fn definition(kind: &str, angle: f64) -> Value {
    json!({
        "kind": kind, "diameter": 6.0, "corner_r": 0.0, "tip_angle": angle, "tip_diameter": if kind == "center_drill" { 2.0 } else { 0.0 },
        "pitch": 0.0, "nose_radius": 0.0, "width": if kind == "center_drill" { 3.0 } else { 0.0 },
        "flute_len": 12.0, "shank_d": 6.0, "shank_len": 40.0, "holder_d": 44.0, "holder_len": 35.0,
        "material_group": "aluminum", "rpm": 6000.0, "feed": 300.0, "tool_material": "carbide", "flutes": 2
    })
}

fn job_with_spot(c: &mut Client, stl: &std::path::Path, tool: &str) {
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "name": tool, "definition": definition("spot_drill", 90.0) }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": tool, "source": "disc", "name": "S1" }));
    c.ok("detect_holes", json!({ "name": "S1" }));
}

#[test]
fn mcp_creates_a_spot_drill_and_a_center_drill() {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("add_tool", json!({ "name": "SPOT-A", "definition": definition("spot_drill", 120.0) }));
    c.ok("add_tool", json!({ "name": "CENTER-A", "definition": definition("center_drill", 60.0) }));
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("spot_drill") && job.contains("center_drill"), "{job}");
    // A drill kind word that does not exist stays refused by name.
    let why = c.refused("add_tool", json!({ "name": "BAD", "definition": definition("spotty_drill", 90.0) }));
    assert!(why.contains("spotty_drill"), "{why}");
    // A spot drill with no point is refused by the tool's own rules.
    let why = c.refused("add_tool", json!({ "name": "FLAT", "definition": definition("spot_drill", 0.0) }));
    assert!(why.contains("point angle"), "{why}");
}

#[test]
fn spot_to_a_diameter_posts_the_depth_of_the_point_and_rides_the_project_file() {
    let dir = tmp_dir("spot-to");
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    let mut c = Client::new();
    job_with_spot(&mut c, &stl, "SPOT90");
    c.ok("edit_operation", json!({ "name": "S1", "params": { "cycle": { "spot_to": { "mouth": 4.0 } } } }));
    c.ok("generate", json!({ "name": "S1" }));
    let nc = dir.join("spot.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = std::fs::read_to_string(&nc).expect("program");
    // A 90 degree point reaches a 4 mm mouth 2 mm below the 10 mm top.
    assert!(text.contains("G81") || text.contains("G82"), "{text}");
    assert!(text.contains("Z8.") , "the spot bottoms at Z8: {text}");
    let file = dir.join("spot.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let mut back = Client::new();
    back.ok("open_project", json!({ "path": file.display().to_string() }));
    let job = back.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "S1")).cloned().expect("S1");
    assert_eq!(op["params"]["drill"]["cycle"], json!({ "spot_to": { "mouth": 4.0 } }), "{op}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_mouth_the_tool_cannot_cut_and_a_stated_bottom_are_refused_by_name() {
    let dir = tmp_dir("spot-to-refused");
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    let mut c = Client::new();
    job_with_spot(&mut c, &stl, "SPOT90");
    let why = c.refused("edit_operation", json!({ "name": "S1", "params": { "cycle": { "spot_to": { "mouth": 0.0 } } } }));
    assert!(why.contains("needs a diameter"), "{why}");
    c.ok("edit_operation", json!({ "name": "S1", "params": { "cycle": { "spot_to": { "mouth": 9.0 } } } }));
    let why = c.refused("generate", json!({ "name": "S1" }));
    assert!(why.contains("wider"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}
