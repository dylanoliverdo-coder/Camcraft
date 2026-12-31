//! #5107: the sheet lead plan on the Waterjet Profile over MCP - the
//! params patch sets the lead styles, the corner start, the lead
//! overrides and the cut sequence on the keys of the plasma profile,
//! through the undoable edit; a bad number is refused by name and
//! changes nothing; a G41/G42 override meets the nozzle's kerf; the
//! generator takes a safe sequence and refuses an unsafe one by name;
//! the project file keeps the plan, and a file with no plan keys opens
//! with the default plan and its path current.
//! Provenance: our own MCP tests over the holed plate of `mcp_waterjet.rs`;
//! the rules they pin are cited in `crates/motion/src/sheet/lead_plan.rs`.

use super::*;

const KEYS: [&str; 6] = ["lead_in_style", "lead_out_style", "corner_start", "edge_start", "contour_leads", "cut_sequence"];

fn refused(c: &mut Client, name: &str, args: Value) -> String {
    let (err, body) = c.call(name, args);
    assert!(err, "{name} should have refused: {body}");
    body.as_str().expect("tool error text").to_owned()
}

fn generate(c: &mut Client) -> Value {
    c.ok("generate", json!({ "name": "Jet1" }))["generated"][0].clone()
}

fn status(c: &mut Client) -> Value {
    c.ok("get_job", json!({}))["operations"].as_array().and_then(|ops| ops.iter().find(|o| o["name"] == json!("Jet1"))).expect("Jet1")
        ["status"]
        .clone()
}

/// The holed plate under a 0.8 mm nozzle, with straight leads (the
/// operation's word from before the plan).
fn jet_job(dir: &std::path::Path) -> Client {
    let mch = dir.join("wj.mch");
    std::fs::write(&mch, WATERJET).expect("write mch");
    let stl = dir.join("plate.stl");
    pocket_support::write_stl(&holed_plate(), &stl);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("load_machine", json!({ "path": mch }));
    c.ok("add_tool", json!({ "catalog": "PT-KERF-150", "name": "T0" }));
    let mut def = c.ok("get_job", json!({}))["tools"][0]["definition"].clone();
    def["kind"] = json!("waterjet");
    def["diameter"] = json!(0.8);
    c.ok("add_tool", json!({ "name": "Nozzle", "definition": def }));
    c.ok("import_model", json!({ "path": stl, "name": "plate" }));
    c.ok("add_operation", json!({
        "kind": "Waterjet Profile", "name": "Jet1", "tool": "Nozzle", "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "feed": 250.0, "lead": "straight" }
    }));
    c
}

fn tmp(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("camcraft-mcp-waterjet-5107-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("temp directory");
    path
}

#[test]
fn waterjet_mcp_sets_the_lead_plan_undoably_and_refuses_bad_numbers_by_name() {
    let dir = tmp("edit");
    let mut c = jet_job(&dir);
    let kinds = c.ok("list_operation_types", json!({})).to_string();
    for field in KEYS {
        assert!(kinds.contains(field), "list_operation_types names {field}");
    }
    let before = c.params();
    for key in KEYS {
        assert!(before.get(key).is_none(), "the default plan writes no {key}: {before}");
    }
    let plan = json!({
        "lead_in_style": "tangent",
        "lead_out_style": { "angled": 120.0 },
        "corner_start": true,
        "contour_leads": [{ "contour": 2, "lead_in": 1.0, "lead_in_style": "perpendicular" }]
    });
    c.ok("edit_operation", json!({ "name": "Jet1", "params": plan }));
    let p = c.params();
    assert_eq!(p["lead_in_style"], json!("tangent"));
    assert_eq!(p["lead_out_style"], json!({ "angled": 120.0 }));
    assert_eq!(p["corner_start"], json!(true));
    assert_eq!(p["contour_leads"][0]["lead_in_style"], json!("perpendicular"));
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before, "one undo step clears the plan");
    c.ok("redo", json!({}));
    assert_eq!(c.params(), p, "redo restores it");
    let job = c.ok("get_job", json!({}));
    for (bad, word) in [
        (json!({ "lead_in_style": { "angled": 0.0 } }), "waterjet profile: the angle of an angled lead-in must lie between 0 and 180 degrees"),
        (json!({ "cut_sequence": [1, 1] }), "names contour 1 two times"),
        (json!({ "contour_leads": [{ "contour": 1 }, { "contour": 1 }] }), "contour 1 has two lead overrides"),
    ] {
        let why = refused(&mut c, "edit_operation", json!({ "name": "Jet1", "params": bad }));
        assert!(why.contains(word), "{why}");
    }
    // The kerf is the nozzle's own (0.8 mm): under G41/G42 a lead
    // override shorter than its 0.4 mm radius is refused at the edit.
    let short = json!({ "control_comp": true, "lead_in": 3.0, "lead_out": 3.0, "contour_leads": [{ "contour": 1, "lead_in": 0.1 }] });
    let why = refused(&mut c, "edit_operation", json!({ "name": "Jet1", "params": short }));
    assert!(why.contains("the lead override of contour 1") && why.contains("kerf radius (0.400 mm)"), "{why}");
    assert_eq!(c.ok("get_job", json!({})), job, "a refused edit changes nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn waterjet_mcp_lead_plan_generates_orders_saves_and_reopens() {
    let dir = tmp("generate");
    let mut c = jet_job(&dir);
    assert_eq!(generate(&mut c)["status"], json!("ok"));
    // A file saved with the default plan has no plan key, opens with the
    // default plan, and its path stays current. (That the default plan
    // keeps the stamp of the code before #5107 is pinned in
    // `waterjet_profile::a_default_lead_plan_keeps_the_stamp_of_each_earlier_waterjet_op`.)
    let plain = dir.join("plain.camproj");
    c.ok("save_project", json!({ "path": plain }));
    let text = std::fs::read_to_string(&plain).expect("saved");
    for key in KEYS {
        assert!(!text.contains(&format!("\"{key}\"")), "a default plan writes no {key}");
    }
    let mut d = Client { server: Server::new(), next: 1 };
    d.ok("open_project", json!({ "path": plain }));
    assert_eq!(d.params(), c.params());
    assert_eq!(status(&mut d), json!("ok"), "a file with no plan keys opens with its path current");
    // The plate's outline is contour 1 and its hole contour 2: the hole
    // first is the safe sequence, the outline first is refused by name.
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "cut_sequence": [1, 2], "corner_start": true } }));
    let why = refused(&mut c, "generate", json!({ "name": "Jet1" }));
    assert!(why.contains("the cut sequence cuts contour 1 (picked contour 1) before contour 2"), "{why}");
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "cut_sequence": [2, 1] } }));
    let made = generate(&mut c);
    assert_eq!(made["status"], json!("ok"), "{made}");
    let words = made.to_string();
    assert!(words.contains("cut in the operation's own sequence") && words.contains("starts at its outside corner"), "{made}");
    let file = dir.join("leads.camproj");
    c.ok("save_project", json!({ "path": file }));
    let saved = std::fs::read_to_string(&file).expect("saved");
    assert!(saved.contains("\"corner_start\"") && saved.contains("\"cut_sequence\""), "the file keeps the plan");
    let mut e = Client { server: Server::new(), next: 1 };
    e.ok("open_project", json!({ "path": file }));
    assert_eq!(e.params(), c.params(), "the plan round-trips the project file");
    assert_eq!(status(&mut e), json!("ok"));
    // A hole cannot be started from the plate edge: refused by name.
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "edge_start": true } }));
    let why = refused(&mut c, "generate", json!({ "name": "Jet1" }));
    assert!(why.contains("is a hole - an edge start cannot reach it"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}
