//! #6144: the Probe operation's rectangular boss and pocket modes over
//! MCP - `list_operation_types` names the two modes and the `size`
//! field, `add_operation` and `edit_operation` take them (a web or a
//! slot is one size of 0), a negative size is refused at the edge, and
//! the Tormach post writes the size of the generated rectangle.
//!
//! Provenance: CamCraft's own MCP server and probe parameters; general
//! touch-probe practice; our own fixture (the 40 x 40 x 15 test box).

use super::{tmp_dir, write_box_stl, Client};
use serde_json::json;

#[path = "probe_set_wcs.rs"]
mod probe_set_wcs;

#[test]
fn the_rectangular_probe_modes_ride_the_mcp_tools() {
    let dir = tmp_dir("probe-rect");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    // The stock is the finished block: the boss walls are bare to the probe.
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 15.0 } }));
    c.ok("add_tool", json!({ "catalog": "PRB-0400" }));

    let kinds = c.ok("list_operation_types", json!({}));
    let probe = kinds["kinds"].as_array().and_then(|k| k.iter().find(|k| k["key"] == json!("probe"))).cloned();
    let probe = probe.expect("the Probe kind is listed");
    let text = probe.to_string();
    assert!(text.contains("rect_boss") && text.contains("rect_pocket"), "both modes are listed: {probe}");
    assert!(probe["fields"].as_array().is_some_and(|f| f.iter().any(|f| f["name"] == json!("size"))), "{probe}");

    // The test box (40 x 40, top Z 15, centred on the origin) as a boss.
    let params = json!({ "mode": "rect_boss", "size": [40.0, 40.0], "target": [0.0, 0.0, 15.0], "overtravel": 1.0 });
    let add = c.ok("add_operation", json!({ "kind": "Probe", "tool": "PRB-0400", "params": params }));
    let name = add["operation"].as_str().expect("operation name").to_owned();
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["probe"]["mode"], json!("rect_boss"), "{job}");
    assert_eq!(job["operations"][0]["params"]["probe"]["size"], json!([40.0, 40.0]), "{job}");

    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let nc = dir.join("rect.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));
    let prog = std::fs::read_to_string(&nc).expect("the program was written");
    // #6143's size record: the X size follows the two deviations.
    assert!(prog.contains("#192=[[#100-#103]-44]"), "40 mm + the 4 mm ball:\n{prog}");

    // A web probed across X only; then a negative size is refused.
    let edit = c.ok("edit_operation", json!({ "name": name, "params": { "size": [40.0, 0.0] } }));
    assert_eq!(edit["params"]["probe"]["size"], json!([40.0, 0.0]), "{edit}");
    let err = c.refused("edit_operation", json!({ "name": name, "params": { "size": [-1.0, 5.0] } }));
    assert!(err.contains("a rectangular size must not be negative"), "{err}");

    // The command door refuses a rectangle the cycle cannot probe, by the
    // cycle's own words, when the operation is edited or added - not first
    // at generation.
    let err = c.refused("edit_operation", json!({ "name": name, "params": { "size": [0.0, 0.0] } }));
    assert!(err.contains("needs a size in X or in Y"), "{err}");
    // A slot as wide as the 4 mm ball has no room for it and a back-off.
    let slot = json!({ "mode": "rect_pocket", "size": [20.0, 4.0] });
    let err = c.refused("edit_operation", json!({ "name": name, "params": slot }));
    assert!(err.contains("4.000 mm wide in Y") && err.contains("4.000 mm stylus ball"), "{err}");
    let slot = json!({ "mode": "rect_pocket", "size": [20.0, 4.0], "target": [0.0, 0.0, 15.0] });
    let err = c.refused("add_operation", json!({ "kind": "Probe", "tool": "PRB-0400", "params": slot }));
    assert!(err.contains("4.000 mm wide in Y") && err.contains("4.000 mm stylus ball"), "{err}");
    let bare = json!({ "mode": "rect_boss", "target": [0.0, 0.0, 15.0] });
    let err = c.refused("add_operation", json!({ "kind": "Probe", "tool": "PRB-0400", "params": bare }));
    assert!(err.contains("needs a size in X or in Y"), "{err}");
    // The refused edits changed nothing: the web still stands.
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"].as_array().map(Vec::len), Some(1), "{job}");
    assert_eq!(job["operations"][0]["params"]["probe"]["size"], json!([40.0, 0.0]), "{job}");
    let _ = std::fs::remove_dir_all(&dir);
}
