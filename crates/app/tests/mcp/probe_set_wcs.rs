//! #7132: the Probe operation's `set_wcs` over MCP. `list_operation_types`
//! says what the field does (it writes G54..G59) and that `null` measures
//! only; it states the default of a new Probe op, which the post honours
//! (`G10 L20 P1`). `null` posts the measure-only form, and a `-1` (the
//! post protocol's word for "none") is refused by the command door with
//! the spelling to use. The sibling `size` says what its 0 means.
//!
//! Provenance: CamCraft's own MCP server and probe parameters; general
//! touch-probe practice; our own fixture (the 40 x 40 x 15 test box).

use super::{tmp_dir, write_box_stl, Client};
use serde_json::{json, Value};

fn field(probe: &Value, name: &str) -> Value {
    probe["fields"]
        .as_array()
        .and_then(|f| f.iter().find(|f| f["name"] == json!(name)))
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn the_probe_set_wcs_field_says_what_it_writes_and_how_to_measure_only() {
    let dir = tmp_dir("probe-set-wcs");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 15.0 } }));
    c.ok("add_tool", json!({ "catalog": "PRB-0400" }));

    let kinds = c.ok("list_operation_types", json!({}));
    let probe = kinds["kinds"].as_array().and_then(|k| k.iter().find(|k| k["key"] == json!("probe"))).cloned();
    let probe = probe.expect("the Probe kind is listed");
    let wcs = field(&probe, "set_wcs");
    assert_eq!(wcs["default"], json!(0), "a new Probe op sets G54 - the stated default: {wcs}");
    assert_eq!(wcs["nullable"], json!(true), "set_wcs takes null: {wcs}");
    let text = wcs["description"].as_str().unwrap_or_default();
    assert!(text.contains("G54..G59") && text.contains("G10"), "says what it writes: {wcs}");
    assert!(text.contains("null") && text.contains("measure only"), "says how to measure only: {wcs}");
    assert_eq!(wcs["range"], json!({ "min": 0, "max": 5, "unit": "slot" }), "{wcs}");
    let size = field(&probe, "size");
    assert!(size["description"].as_str().is_some_and(|d| d.contains("0 skips")), "{size}");
    assert!(kinds["note"].as_str().is_some_and(|n| n.contains("\"nullable\"")), "{kinds}");

    // A new op without set_wcs takes the stated default and writes G54.
    let params = json!({ "mode": "rect_boss", "size": [40.0, 40.0], "target": [0.0, 0.0, 15.0], "overtravel": 1.0 });
    let add = c.ok("add_operation", json!({ "kind": "Probe", "tool": "PRB-0400", "params": params }));
    let name = add["operation"].as_str().expect("operation name").to_owned();
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["probe"]["set_wcs"], json!(0), "{job}");
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let nc = dir.join("set.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));
    let prog = std::fs::read_to_string(&nc).expect("the program was written");
    assert!(prog.contains("G10 L20 P1"), "the default sets G54:\n{prog}");

    // -1 is the post protocol's "none", not an MCP value: refused by name.
    let err = c.refused("edit_operation", json!({ "name": name, "params": { "set_wcs": -1 } }));
    assert!(err.contains("set_wcs") && err.contains("null"), "{err}");
    let err = c.refused("edit_operation", json!({ "name": name, "params": { "set_wcs": 6 } }));
    assert!(err.contains("G54..G59"), "{err}");

    // null: measure only - no work offset is written.
    let edit = c.ok("edit_operation", json!({ "name": name, "params": { "set_wcs": null } }));
    assert!(edit["params"]["probe"].get("set_wcs").is_none(), "{edit}");
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let nc = dir.join("measure.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));
    let prog = std::fs::read_to_string(&nc).expect("the program was written");
    assert!(!prog.contains("G10 L20"), "measure only writes no offset:\n{prog}");
    // #7106: in tolerance a measure-only probe runs on (no M0); its values
    // are on the DEBUG lines.
    assert!(!prog.lines().any(|l| l == "M0"), "measure only runs on in tolerance:\n{prog}");
    assert!(prog.contains("(DEBUG, PROBE "), "measure only shows its values:\n{prog}");
    let _ = std::fs::remove_dir_all(&dir);
}
