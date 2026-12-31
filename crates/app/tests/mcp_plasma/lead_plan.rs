//! #4586: the plasma lead plan over MCP - the params patch sets the lead
//! styles, the corner start, the lead overrides and the cut sequence
//! through the undoable edit; a bad number is refused by name and
//! changes nothing; the generator takes a safe sequence and refuses an
//! unsafe one by name; the project file keeps the plan; an edge start
//! reads the stock outline as the plate.

use super::*;

fn plan() -> Value {
    json!({
        "lead_in_style": "tangent",
        "lead_out_style": { "angled": 30.0 },
        "corner_start": true,
        "contour_leads": [{ "contour": 1, "lead_in": 2.0, "lead_in_style": "perpendicular" }]
    })
}

fn generate(c: &mut Client) -> Value {
    c.ok("generate", json!({ "name": "Plasma1" }))["generated"][0].clone()
}

#[test]
fn plasma_mcp_sets_the_lead_plan_undoably_and_refuses_bad_numbers_by_name() {
    let dir = tmp_dir("leads-edit");
    let mut c = plasma_job(&dir);
    let kinds = c.ok("list_operation_types", json!({})).to_string();
    for field in ["lead_in_style", "lead_out_style", "corner_start", "edge_start", "contour_leads", "cut_sequence"] {
        assert!(kinds.contains(field), "list_operation_types names {field}");
    }
    let before = c.params();
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": plan() }));
    let p = c.params();
    assert_eq!(p["lead_in_style"], json!("tangent"));
    assert_eq!(p["lead_out_style"], json!({ "angled": 30.0 }));
    assert_eq!(p["corner_start"], json!(true));
    assert_eq!(p["contour_leads"][0]["lead_in_style"], json!("perpendicular"));
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before, "one undo step clears the plan");
    c.ok("redo", json!({}));
    assert_eq!(c.params(), p, "redo restores it");
    let job = c.ok("get_job", json!({}));
    for (bad, word) in [
        (json!({ "lead_in_style": { "angled": 0.0 } }), "the angle of an angled lead-in"),
        (json!({ "cut_sequence": [1, 1] }), "names contour 1 two times"),
        (json!({ "contour_leads": [{ "contour": 1 }, { "contour": 1 }] }), "contour 1 has two lead overrides"),
        (json!({ "contour_leads": [{ "contour": 2, "lead_out": -1.0 }] }), "the lead-out must be zero or more"),
    ] {
        let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": bad }));
        assert!(why.contains(word), "{why}");
    }
    assert_eq!(c.ok("get_job", json!({})), job, "a refused edit changes nothing");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn plasma_mcp_lead_plan_generates_orders_saves_and_reopens() {
    let dir = tmp_dir("leads-generate");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": plan() }));
    let made = generate(&mut c);
    assert_eq!(made["status"], json!("ok"), "{made}");
    assert!(made.to_string().contains("starts at its outside corner"), "{made}");
    // The plate's outline is contour 1 and its hole contour 2: the hole
    // first is the safe sequence, the outline first is refused by name.
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "cut_sequence": [1, 2] } }));
    let why = c.refused("generate", json!({ "name": "Plasma1" }));
    assert!(why.contains("the cut sequence cuts contour 1 (picked contour 1) before contour 2"), "{why}");
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "cut_sequence": [2, 1] } }));
    let made = generate(&mut c);
    assert_eq!(made["status"], json!("ok"), "{made}");
    assert!(made.to_string().contains("cut in the operation's own sequence"), "{made}");
    let file = dir.join("leads.camproj");
    c.ok("save_project", json!({ "path": file }));
    let saved = std::fs::read_to_string(&file).expect("saved");
    for key in ["\"lead_in_style\"", "\"corner_start\"", "\"contour_leads\"", "\"cut_sequence\""] {
        assert!(saved.contains(key), "the file keeps {key}");
    }
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.params(), c.params(), "the plan round-trips the project file");
    // A hole cannot be started from the plate edge: refused by name.
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "edge_start": true } }));
    let why = c.refused("generate", json!({ "name": "Plasma1" }));
    assert!(why.contains("is a hole - an edge start cannot reach it"), "{why}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

/// A solid 40 x 40 x 5 mm plate.
fn solid_plate() -> Mesh {
    let ring = |z: f64| [Point3::new(-20.0, -20.0, z), Point3::new(20.0, -20.0, z), Point3::new(20.0, 20.0, z), Point3::new(-20.0, 20.0, z)];
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let (lo, hi) = (ring(0.0), ring(5.0));
    let mut facets = Vec::new();
    facets.extend(quad(hi[0], hi[1], hi[2], hi[3]));
    facets.extend(quad(lo[0], lo[3], lo[2], lo[1]));
    for i in 0..4 {
        let j = (i + 1) % 4;
        facets.extend(quad(lo[i], lo[j], hi[j], hi[i]));
    }
    Mesh::from_facets(facets)
}

#[test]
fn plasma_mcp_edge_start_reads_the_stock_outline_as_the_plate() {
    let dir = tmp_dir("leads-edge");
    let stl = dir.join("solid.stl");
    pocket_support::write_stl(&solid_plate(), &stl);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 1300PL" }));
    c.ok("add_tool", json!({ "catalog": TORCH }));
    c.ok("import_model", json!({ "path": stl }));
    c.ok("add_operation", json!({
        "kind": "Plasma Profile", "name": "Plasma1", "tool": TORCH, "source": "solid",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "lead_in": 4.0, "lead_out": 3.0, "edge_start": true }
    }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 5.0 } }));
    let made = generate(&mut c);
    assert_eq!(made["status"], json!("ok"), "{made}");
    assert!(made.to_string().contains("starts off the plate edge"), "{made}");
    assert!(made.to_string().contains("a straight lead-in of"), "the lead crosses the stock margin: {made}");
    // PathPilot probes the plate with G15 at each pierce point: an edge
    // start pierces off the plate, so the post refuses it and writes no
    // file - also after the project file is saved and opened again.
    let probe = "PathPilot probes the plate with G15 at the pierce point";
    let out = dir.join("edge.nc");
    let why = c.refused("post", json!({ "post": POST, "output": out }));
    assert!(why.contains(probe), "{why}");
    assert!(!out.exists(), "a refused post writes no file");
    let file = dir.join("edge.camproj");
    c.ok("save_project", json!({ "path": file }));
    assert!(std::fs::read_to_string(&file).expect("saved").contains("\"edge_start\": true"), "the cached record keeps the edge start");
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.ok("get_job", json!({}))["operations"][0]["status"], json!("ok"));
    let why = d.refused("post", json!({ "post": POST, "output": out }));
    assert!(why.contains(probe), "{why}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn plasma_mcp_lead_plan_is_in_the_stamp_and_a_short_g41_override_meets_the_torch_kerf() {
    let dir = tmp_dir("leads-stamp");
    let mut c = plasma_job(&dir);
    assert_eq!(generate(&mut c)["status"], json!("ok"));
    // The plan is in the op's stamp: a project file whose plan changed
    // after its path was generated opens with that path stale.
    let status = |c: &mut Client| c.ok("get_job", json!({}))["operations"][0]["status"].clone();
    assert_eq!(status(&mut c), json!("ok"));
    let file = dir.join("stamp.camproj");
    c.ok("save_project", json!({ "path": file }));
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("saved")).expect("project JSON");
    assert!(set_in_plasma_params(&mut doc, "lead_in_style", json!("tangent")), "the file holds the plasma params");
    let edited = dir.join("stamp-edited.camproj");
    std::fs::write(&edited, serde_json::to_string(&doc).expect("JSON")).expect("write");
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(status(&mut d), json!("ok"), "the file as saved opens with its path current");
    let mut e = Client::new();
    e.ok("open_project", json!({ "path": edited }));
    assert_eq!(e.params()["lead_in_style"], json!("tangent"));
    assert_eq!(status(&mut e), json!("stale"), "a changed lead plan stales the cached path");
    // The kerf is the torch's own (1.5 mm): under G41/G42 a lead override
    // shorter than the 0.75 mm kerf radius is refused at the edit.
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "comp": "control" } }));
    let job = c.ok("get_job", json!({}));
    let short = json!({ "contour_leads": [{ "contour": 1, "lead_in": 0.1 }] });
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": short }));
    assert!(why.contains("the lead override of contour 1") && why.contains("kerf radius (0.750 mm)"), "{why}");
    assert_eq!(c.ok("get_job", json!({})), job, "a refused edit changes nothing");
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "contour_leads": [{ "contour": 1, "lead_in": 0.8 }] } }));
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

/// Set `key` in the plasma params object of a saved project (the object
/// that holds `overburn` and `lead_out`). `true` when one was found.
fn set_in_plasma_params(v: &mut Value, key: &str, to: Value) -> bool {
    match v {
        Value::Object(m) if m.contains_key("overburn") && m.contains_key("lead_out") => {
            m.insert(key.into(), to);
            true
        }
        Value::Object(m) => m.values_mut().any(|x| set_in_plasma_params(x, key, to.clone())),
        Value::Array(a) => a.iter_mut().any(|x| set_in_plasma_params(x, key, to.clone())),
        _ => false,
    }
}
