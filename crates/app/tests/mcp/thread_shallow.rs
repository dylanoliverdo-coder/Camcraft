//! #9122: a blind thread that is not deeper than the climb of its lead-in
//! arc has no turn in the hole. Generate refuses it by name, verify names
//! the operation and nothing posts; a deeper thread of the same job posts.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::Path;

use serde_json::{Value, json};

use super::{Client, tmp_dir};

/// The plate's top.
const TOP: f64 = 5.0;

/// The lowest Z word of a G02 or G03 block of `nc`: the posted arcs.
fn lowest_arc_end(nc: &str) -> f64 {
    nc.lines()
        .filter(|l| l.contains("G02") || l.contains("G03") || l.contains("G2 ") || l.contains("G3 "))
        .filter_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')))
        .filter_map(|z| z.parse::<f64>().ok())
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_blind_thread_with_no_turn_in_the_hole_is_refused_and_never_posts() {
    let dir = tmp_dir("thread_shallow");
    let plate = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": plate.display().to_string(), "name": "part" }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    // The plain 6.8 mm hole at X42, drilled through, then the 1.25 mm pitch mill.
    for (kind, tool, name) in [("Drill", "DR-0680", "Open"), ("Thread", "TM-0600-P125", "Mill")] {
        c.ok("add_tool", json!({ "catalog": tool }));
        c.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": "part", "name": name }));
        c.ok("add_picked_hole", json!({ "name": name, "at": [45.4, 12.0, 2.5] }));
    }
    c.ok("generate", json!({ "name": "Open" }));
    let nc = dir.join("thread.nc");
    let post = json!({ "output": nc.display().to_string(), "post": "Fanuc" });
    for depth in [0.25, 0.31] {
        c.ok("edit_operation", json!({ "name": "Mill", "params": { "bottom_z": TOP - depth } }));
        // #10070: the drill of the pair reads the depth of its thread, so a
        // new bottom makes it Stale. Only the thread holds the post here.
        c.ok("generate", json!({ "name": "Open" }));
        let why = c.refused("generate", json!({ "name": "Mill" }));
        assert!(why.contains(&format!("is {depth:.3} mm deep")) && why.contains("at least 0.314 mm; one whole turn needs 1.563 mm"), "{why}");
        let verdict = c.ok("verify", json!({}));
        assert_eq!(verdict["ok"], json!(false), "{verdict}");
        let why = c.refused("post", post.clone());
        assert!(why.contains("Mill"), "{why}");
        assert!(!nc.exists(), "no program is written");
    }
    // Under one whole turn the thread is cut, and generate says how much of it.
    for (depth, part) in [(0.314, Some("less than 0.01 of one turn")), (1.0, Some("0.55 of one turn")), (2.0, None)] {
        c.ok("edit_operation", json!({ "name": "Mill", "params": { "bottom_z": TOP - depth } }));
        c.ok("generate", json!({ "name": "Open" }));
        let made = c.ok("generate", json!({ "name": "Mill" })).to_string();
        assert_eq!(made.contains("one whole turn needs 1.563 mm of depth"), part.is_some(), "depth {depth}: {made}");
        assert!(part.is_none_or(|p| made.contains(p)), "depth {depth}: {made}");
        assert_eq!(c.ok("verify", json!({}))["ok"], json!(true), "depth {depth}");
        let posted: Value = c.ok("post", post.clone());
        let low = lowest_arc_end(&std::fs::read_to_string(&nc).expect("posted"));
        assert!(low < TOP, "depth {depth}: the lowest posted arc ends below the top, not at Z{low}: {posted}");
        std::fs::remove_file(&nc).expect("removed");
    }
}
