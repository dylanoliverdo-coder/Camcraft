//! #9770: the MCP `load_machine` tool with a path refuses a machine file
//! whose stated spindle limit is not a number, for the document and for a
//! setup. The refusal names the file and the field, and mounts nothing.
//! Provenance: our own tests over our own MCP server.

use super::Client;
use serde_json::{json, Value};

const PICOMAX: &str = include_str!("../../../../assets/machines/fehlmann-picomax55.mch");

#[test]
fn load_machine_by_path_refuses_a_spindle_limit_that_is_a_text() {
    let mut file: Value = serde_json::from_str(PICOMAX).expect("json");
    file["kinematics"]["default"]["parts"][1]["parts"][0]["spindle"]["max_speed"] = json!("4500");
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("text-speed.mch");
    std::fs::write(&path, file.to_string()).expect("write");
    let mut c = Client::new();
    c.ok("add_setup", json!({ "name": "Setup1" }));
    let before = c.ok("get_job", json!({}));
    for args in [json!({ "path": path }), json!({ "path": path, "setup": "Setup1" })] {
        let why = c.refused("load_machine", args);
        assert!(why.contains("text-speed.mch"), "names the file: {why}");
        assert!(why.contains("spindle max_speed: \"4500\" must be a number above 0"), "names the value: {why}");
        assert_eq!(c.ok("get_job", json!({})), before, "a refusal changes nothing");
    }
}
