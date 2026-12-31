//! #7191: `simulate_gcode` reads a vise and a pair of parallels by their
//! meshes, as `verify` does. A drill through the open gap between the two
//! bars is no fixture strike; a drill over a bar still is one.
//! Provenance: synthetic drilling programs over the built-in vise and
//! parallels of the MCP server's own document.

use super::Client;
use serde_json::json;
use std::fs;

/// The issue's job: a 4 x 2.5 x 0.75 in block (Z 0..19.05) in the 4 in
/// vise (jaw top at Z 6.35) on parallels: two bars at |Y| 28.575..31.75
/// with their top at Z 0. The drill is 6 mm.
fn job() -> Client {
    let mut c = Client::new();
    c.ok("add_setup", json!({}));
    c.ok("set_stock", json!({ "box": { "dx": 101.6, "dy": 63.5, "dz": 19.05 } }));
    c.ok("add_builtin_vise", json!({ "size": "4 in", "fit_to_stock": true }));
    c.ok("add_accessory", json!({ "kind": "parallels", "under_stock_in_vise": "Vise 4 in", "above": 12.7 }));
    c.ok("add_tool", json!({ "catalog": "DR-0600" }));
    c
}

/// Drill one hole at X 38 and the given Y, through the block to Z -2.82,
/// rapid back into it, then peck it again with a G73 cycle. Returns the
/// report's fixture findings as `(line, message)`.
fn drill_at(c: &mut Client, y: f64) -> Vec<(u64, String)> {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let path = dir.path().join("drill.nc");
    let nc = [
        "G21 G90 G54",
        "T1 M6",
        &format!("G0 X38 Y{y} Z40"),
        "G0 Z21",
        "G1 Z8 F200",
        "G1 Z2",
        "G1 Z-2.82",
        "G0 Z21",
        "G0 Z-2.5",
        "G0 Z40",
        &format!("G98 G73 X38 Y{y} Z-2.82 R21 Q5 F200"),
        "G80",
        "M30",
    ]
    .join("\n");
    fs::write(&path, nc).expect("NC fixture");
    let report = c.ok(
        "simulate_gcode",
        json!({ "path": path, "dialect": "fanuc", "initial_position_mm": [38, y, 60], "tool_map": { "1": "DR-0600" } }),
    );
    assert!(report["move_count"].as_u64().is_some_and(|n| n > 12), "the cycle is expanded: {report}");
    let rows = report["findings"].as_array().expect("findings");
    rows.iter()
        .filter(|f| f["kind"] == "fixture")
        .map(|f| (f["line"].as_u64().unwrap_or(0), f["message"].as_str().unwrap_or_default().to_owned()))
        .collect()
}

#[test]
fn a_drill_in_the_gap_between_the_parallels_is_no_fixture_strike() {
    let mut c = job();
    for y in [23.0, -23.0] {
        // The hole edge is at |Y| 26: 2.575 mm inside the bars.
        let found = drill_at(&mut c, y);
        assert!(found.is_empty(), "Y {y}: {found:?}");
    }
}

#[test]
fn a_drill_over_a_parallel_bar_is_still_a_fixture_strike() {
    let mut c = job();
    for y in [28.0, -28.0] {
        // The drill spans |Y| 25..31: over the bar, 0.75 mm off the jaw.
        let found = drill_at(&mut c, y);
        let at = |line: u64, what: &str| found.iter().any(|(l, m)| *l == line && m.starts_with(what));
        assert!(at(7, "flute at move"), "Y {y}: the feed into the bar, line 7: {found:?}");
        assert!(at(9, "rapid at move"), "Y {y}: the rapid into the bar, line 9: {found:?}");
        assert!(at(11, "flute at move"), "Y {y}: the peck cycle into the bar, line 11: {found:?}");
        assert!(!found.iter().any(|(l, _)| (3..=6).contains(l)), "Y {y}: above the bar is clear: {found:?}");
    }
}
