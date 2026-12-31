//! #7212: a 2D Pocket whose Top Z is below the top of an island in its
//! floor. The rough pass has cleared the area around the island to just
//! above the floor, and the floor pass starts 0.5 mm above the floor. Its
//! links run at the retract plane, over the island; its entries beside
//! the island and the pocket walls start over the wall tops and feed
//! down, never a rapid into them. `verify` finds no rapid through stock,
//! for each link mode.
//!
//! Gate map (#7212): covers app::operation (generate, top_stock),
//! app::mcp (job, edit), sim::verify.
//! Provenance: our own plate-with-island fixture for #7212; no vendor
//! material consulted.

use super::{floor_at, job};
use crate::pocket_support::height_field;
use serde_json::{json, Value};

/// A 120 x 80 x 20 block with a 100 x 60 pocket to z 10 and a 60 x 30
/// island in it that stands to the model top (z 20).
fn island_pocket() -> camcraft_app::geometry::Mesh {
    let xs = [-60.0, -50.0, -30.0, 30.0, 50.0, 60.0];
    let ys = [-40.0, -30.0, -15.0, 15.0, 30.0, 40.0];
    height_field(&xs, &ys, |i, j| match (i, j) {
        (2, 2) => 20.0,
        (1..=3, 1..=3) => 10.0,
        _ => 20.0,
    })
}

fn below_top(mm: f64) -> Value {
    json!({ "reference": "top_of_model", "offset": -mm })
}

#[test]
fn a_floor_pass_below_the_island_top_has_no_rapid_through_stock() {
    let (mut c, dir) = job("top-below-island", &island_pocket(), 0.0, "EM-1200-2FL");
    let (i, f) = floor_at(&mut c, 10.0);
    assert_eq!(f["islands"], json!(1), "{f}");
    for name in ["Rough", "Floor"] {
        c.ok("detect_pockets", json!({ "model": "part", "create": i, "tool": "EM-1200-2FL", "name": name }));
    }
    // The rough leaves 0.127 mm on the floor, as in the report.
    c.ok("edit_operation", json!({ "name": "Rough", "params": { "bottom_z": below_top(9.873), "stock_to_leave": 0.0 } }));
    for link in ["clearance", "retract", "keep_down"] {
        let params = json!({
            "top_z": below_top(9.5), "bottom_z": below_top(10.0), "stepdown": 0.6, "stock_to_leave": 0.0,
            "retract_z": { "reference": "top_of_stock", "offset": 2.0 },
            "links": { "pass": link, "level": link } });
        c.ok("edit_operation", json!({ "name": "Floor", "params": params }));
        let generated = c.ok("generate", json!({}));
        for g in generated["generated"].as_array().cloned().unwrap_or_default() {
            assert_eq!(g["status"], json!("ok"), "links {link}: {generated}");
        }
        let ver = c.ok("verify", json!({}));
        let findings = ver["findings"].as_array().cloned().unwrap_or_default();
        let in_stock: Vec<&Value> = findings.iter().filter(|w| w["kind"] == json!("rapid_in_stock")).collect();
        assert!(in_stock.is_empty(), "links {link}: no rapid through the island or the walls: {ver}");
        assert_eq!(ver["ok"], json!(true), "links {link}: {ver}");
        let floor = ver["operations"]
            .as_array()
            .and_then(|ops| ops.iter().find(|o| o["name"] == json!("Floor")).cloned())
            .unwrap_or_else(|| panic!("Floor in verify: {ver}"));
        let carried = floor["notes"].as_array().is_some_and(|ns| ns.iter().any(|n| n.as_str().is_some_and(|s| s.starts_with("Carried stock:"))));
        assert!(carried, "links {link}: the entries feed down from over the wall tops: {floor}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
