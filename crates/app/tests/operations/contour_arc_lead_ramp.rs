//! #5439: 2D Contour with `entry: "ramp"` over an arc lead-in posts
//! helical `G2`/`G3` moves inside the lead's air instead of ~1262 tiny
//! `0.05 mm` `G1` chords running onto the wall.
//!
//! Provenance: our own integration pin over the MCP surface, verification,
//! and Fanuc / Grbl post-processors; no vendor material consulted.
//!
//! Gate map: covers motion::machining2d (contour_wall_ramp), app::mcp,
//! app::operation, sim::verify, post::post.

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        Self { server: Server::new(), next: 1 }
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let result = self.call(name, args);
        assert_ne!(result["isError"], json!(true), "{name} refused: {result}");
        result["structuredContent"].clone()
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": args }
        });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = reply["result"].clone();
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        result
    }
}

fn setup_arc_ramp_job() -> Client {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 101.0, "dy": 151.0, "dz": 108.0 } }));
    c.ok("add_tool", json!({
        "name": "FM-D50-R4",
        "definition": {
            "kind": "bull_nose",
            "diameter": 50.0,
            "corner_r": 4.0,
            "flute_len": 30.0,
            "shank_d": 32.0,
            "shank_len": 40.0,
            "holder_d": 50.0,
            "holder_len": 40.0,
            "center_cutting": false,
            "material_group": "general",
            "rpm": 2000.0,
            "feed": 1500.0
        }
    }));
    c.ok("add_sketch_recipe", json!({
        "name": "Boss",
        "recipe": {
            "shape": "rectangle",
            "width": 80.0,
            "height": 133.0,
            "corner_radius": 10.0
        }
    }));
    c.ok("add_operation", json!({
        "kind": "2D Contour",
        "name": "C1",
        "tool": "FM-D50-R4",
        "source": "Boss",
        "params": {
            "side": "outside",
            "climb": true,
            "stock_to_leave": 0.3,
            "top_z": { "reference": "top_of_stock", "offset": -4.575 },
            "bottom_z": { "reference": "top_of_stock", "offset": -18.3 },
            "stepdown": 4.575,
            "entry": "ramp",
            "lead": { "linear": null, "arc": { "radius": 20.0 } },
            "links": { "level": "clearance", "approach": { "ramp_angle": 3.0 } },
            "tolerance": 0.01
        }
    }));
    let generated = c.ok("generate", json!({ "name": "C1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["ok"], json!(true), "{ver}");
    c
}

#[test]
fn arc_lead_ramp_posts_helical_arcs_in_fanuc_and_grbl_without_tiny_g1_chords() {
    let mut c = setup_arc_ramp_job();
    let dir = std::env::temp_dir().join(format!("camcraft-5439-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");

    for (post_name, file_name) in [("Fanuc", "fanuc.nc"), ("Grbl 1.1", "grbl.nc")] {
        let out = dir.join(file_name);
        c.ok("post", json!({ "output": out.display().to_string(), "post": post_name }));
        let nc = std::fs::read_to_string(&out).expect("read posted nc");
        let lines: Vec<&str> = nc.lines().collect();
        assert!(
            lines.len() < 100,
            "{post_name}: expected compact helical ramp (<100 lines), got {} lines",
            lines.len()
        );
        let mut cur_z: Option<f64> = None;
        let mut cur_xy: (Option<f64>, Option<f64>) = (None, None);
        let mut helical_arcs = 0usize;
        let mut linear_z_ramps = 0usize;
        for line in &lines {
            let trimmed = line.trim();
            if trimmed.starts_with('(') || trimmed.starts_with('%') || trimmed.starts_with('O') {
                continue;
            }
            let z_val = trimmed
                .split_whitespace()
                .find_map(|tok| tok.strip_prefix('Z').and_then(|s| s.parse::<f64>().ok()));
            // #6138: a lower level's straight feed down from the plunge
            // height (same X and Y) is not a ramp chord.
            let word = |c: char| trimmed.split_whitespace().find_map(|t| t.strip_prefix(c).and_then(|s| s.parse::<f64>().ok()));
            let xy = (word('X'), word('Y'));
            let has_xy = (xy.0.is_some() || xy.1.is_some()) && xy != cur_xy;
            if xy.0.is_some() || xy.1.is_some() {
                cur_xy = xy;
            }
            let z_changed = match (cur_z, z_val) {
                (Some(prev), Some(next)) => (prev - next).abs() > 1e-6,
                _ => false,
            };
            if (trimmed.contains("G02") || trimmed.contains("G03") || trimmed.contains("G2 ") || trimmed.contains("G3 "))
                && z_changed
                && (trimmed.contains('I') || trimmed.contains('J'))
            {
                helical_arcs += 1;
            }
            if (trimmed.contains("G01") || trimmed.contains("G1 ")) && has_xy && z_changed {
                linear_z_ramps += 1;
            }
            if let Some(z) = z_val {
                cur_z = Some(z);
            }
        }
        assert_eq!(
            helical_arcs, 14,
            "{post_name}: expected 14 helical ramp arc blocks (2+4+4+4), got {helical_arcs}:\n{nc}"
        );
        assert_eq!(
            linear_z_ramps, 0,
            "{post_name}: expected 0 linear XY+Z ramp chords, got {linear_z_ramps}:\n{nc}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// #6548: the 2D Contour's level link takes `auto` (the new default of a new operation) and
/// a stated `clearance` (the file default, kept as stated) through the MCP patch.
#[test]
fn the_contour_level_link_words_are_accepted_through_the_patch() {
    let mut c = setup_arc_ramp_job();
    for word in ["auto", "clearance", "retract", "keep_down"] {
        c.ok("edit_operation", json!({ "name": "C1", "params": { "links": { "level": word } } }));
    }
}

#[test]
fn an_auto_contour_patch_refuses_an_invalid_ramp_angle() {
    let mut c = setup_arc_ramp_job();
    let edit = |angle| json!({
        "name": "C1",
        "params": { "links": { "level": "auto", "ramp_angle": angle } }
    });
    let updated = c.ok("edit_operation", edit(4.0));
    let links = &updated["params"]["contour"]["links"];
    assert_eq!(links["level"], json!("auto"), "{updated}");
    assert_eq!(links["ramp_angle"], json!(4.0), "{updated}");

    for angle in [269.0, 0.0] {
        let result = c.call("edit_operation", edit(angle));
        assert_eq!(result["isError"], json!(true), "Auto must refuse {angle}: {result}");
        assert!(
            result["content"][0]["text"].as_str().is_some_and(|text| text.contains("ramp angle")),
            "Auto must name the ramp angle refusal: {result}"
        );
    }

    let restored = c.ok("edit_operation", edit(3.0));
    let links = &restored["params"]["contour"]["links"];
    assert_eq!(links["level"], json!("auto"), "{restored}");
    assert!(links["ramp_angle"].is_null(), "the file omits the restored default: {restored}");
}
