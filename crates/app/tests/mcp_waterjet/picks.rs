//! #3983: the Waterjet Profile's start and exit picks over MCP -
//! `list_operation_types` says the kind takes both, `edit_operation` sets
//! the operation-level `picks` (#3339) through the undoable edit, the
//! generation holds them, and a pick that no profile is near is refused
//! by name.
//! Provenance: our own MCP tests over the holed plate of `mcp_waterjet.rs`
//! (as `mcp_plasma.rs` pins the plasma's picks, #3334).

use super::*;

#[test]
fn waterjet_mcp_edit_operation_sets_the_start_and_exit_picks() {
    let dir = std::env::temp_dir().join(format!("camcraft-mcp-waterjet-3983-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp directory");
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
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "feed": 250.0 }
    }));
    let kinds = c.ok("list_operation_types", json!({}));
    let rows = kinds["kinds"].as_array().expect("the kinds");
    let row = rows.iter().find(|k| k.to_string().contains("Waterjet Profile")).expect("the waterjet row").clone();
    assert_eq!(row["start_exit"], json!({ "start": true, "exit": true, "field": "picks" }), "{row}");
    let before = c.params();
    let picks = json!({ "start": [[20.0, -8.0]], "exit": [[20.0, -14.0]] });
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "picks": picks } }));
    assert_eq!(c.params()["picks"], picks, "the edited params carry the picks");
    let generated = c.ok("generate", json!({ "name": "Jet1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let notes = generated.to_string();
    assert!(notes.contains("start point (20.000, -8.000)") && notes.contains("exit point (20.000, -14.000)"), "{generated}");
    // Undo the generation and the edit: no pick.
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before);
    // A pick far from each profile is refused by name, never moved.
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "picks": { "start": [[60.0, 0.0]] } } }));
    let (_, far) = c.call("generate", json!({ "name": "Jet1" }));
    let far = far.to_string();
    assert!(far.contains("start point (60.000, 0.000)") && far.contains("from the nearest closed profile"), "{far}");
    let _ = std::fs::remove_dir_all(&dir);
}
