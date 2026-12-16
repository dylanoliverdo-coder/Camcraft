//! #3042 (#1880 "done means"): a plasma part drawn as SVG, end to end over
//! MCP. The fixture `tests/fixtures/plasma_plate_with_hole.svg` (a 100 x 60
//! mm plate with one 30 mm hole) is placed with `import_svg`, cut with a
//! Plasma Profile (the 2D contour of a plasma table) on the Tormach 1300PL,
//! posted through the shipped "Tormach PathPilot Plasma" post, and the
//! posted program is pinned as `nc/tormach-plasma/svg_plate_with_hole.nc`.
//!
//! Provenance: our own test; the SVG fixture is hand-written for this repo.

use super::*;

const FIXTURE: &str = "tests/fixtures/plasma_plate_with_hole.svg";
const GOLDEN: &str = "nc/tormach-plasma/svg_plate_with_hole.nc";

/// The posted program of the SVG plate: import, cut, generate, post.
fn post_svg_plate(dir: &Path) -> String {
    let svg = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 1300PL" }));
    c.ok("add_tool", json!({ "catalog": TORCH }));
    c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 80.0, "dz": 6.0 } }));
    let placed = c.ok("import_svg", json!({ "path": svg, "name": "plate" }));
    assert_eq!(placed["chains"], json!({ "closed": 2, "open": 0, "rejected": 0 }), "{placed}");
    assert_eq!(placed["bounds"], json!({ "min": [0.0, 0.0], "max": [100.0, 60.0] }), "{placed}");
    c.ok("add_operation", json!({
        "kind": "Plasma Profile", "name": "Plasma1", "tool": TORCH, "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 6.0, "bottom_z": 0.0,
            "lead_in": 4.0, "lead_out": 3.0, "overburn": 1.0, "pierce_delay": 0.5 }
    }));
    let made = c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(made["generated"][0]["status"], json!("ok"), "{made}");
    let verified = c.ok("verify", json!({}));
    assert_eq!(verified["gate"]["problems"], json!([]), "{verified}");
    let out = dir.join("svg_plate.nc");
    c.ok("post", json!({ "post": POST, "output": out }));
    std::fs::read_to_string(&out).expect("posted file")
}

#[test]
fn svg_plate_with_hole_plasma_profile_posts_to_its_golden() {
    let dir = tmp_dir("svg-golden");
    let nc = post_svg_plate(&dir);
    // The hole is cut before the outline, each lit once.
    for word in ["M200", "M205", "G15", "G16"] {
        assert_eq!(nc.lines().filter(|line| *line == word).count(), 2, "{word} for hole and outline: {nc}");
    }
    // Deterministic: a second document from the same file posts the same bytes.
    assert_eq!(post_svg_plate(&dir), nc, "the post of the SVG plate is stable");
    common::write_golden(GOLDEN, &nc);
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}
