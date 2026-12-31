//! #6000: cutting data answers to the machine the post checks. With no
//! machine mounted, the post judges a setup's operations against the
//! default machine file (12,000 rpm, #2321). `suggest_cutting_data`
//! proposed 22,547 rpm for a 6 mm 4-flute carbide end mill in 6061, and
//! the post then held the program. The suggestion now holds the rpm to
//! the default machine's limit, keeps the chip load (the feed follows the
//! held rpm), says so in its notes, and the applied numbers post.
//! Provenance: our own fixture (the suite's 40 x 40 x 15 box); the
//! 12,000 rpm limit is the repo's own assets/machines/3axis-vmc.mch.
//!
//! Gate map: covers app::cutting (suggest), app::cutting_limits (judged_machine).

use super::{tmp_dir, write_box_stl, Client};
use serde_json::json;

#[test]
fn with_no_machine_mounted_the_suggestion_keeps_to_the_default_machine_spindle() {
    let dir = tmp_dir("cutting-default-machine");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("add_setup", json!({}));
    c.ok("fit_stock", json!({ "margin": 1.0 }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0600-4FL", "name": "F1" }));
    c.ok("set_work_material", json!({ "material": "aluminium_6061" }));

    let sug = c.ok("suggest_cutting_data", json!({ "operation": "F1" }));
    let rpm = sug["rpm"].as_f64().expect("rpm");
    let feed = sug["feed"].as_f64().expect("feed");
    assert_eq!(rpm, 12_000.0, "held to the default machine's spindle limit: {sug}");
    let text = sug.to_string();
    assert!(text.contains("22547 rpm held to the default machine's 12000"), "{sug}");
    assert!(text.contains("no machine is mounted"), "{sug}");
    // The chip load is kept: feed = fz (after thinning) x flutes x rpm, at the held rpm.
    let fz = sug["feed_per_tooth"].as_f64().expect("fz");
    let thinning = sug["thinning_factor"].as_f64().unwrap_or(1.0);
    assert!((feed / (4.0 * rpm) - fz / thinning).abs() < 2e-4, "feed follows the held rpm: {sug}");

    // Applied, the numbers post against the default machine.
    c.ok("apply_cutting_data", json!({ "operation": "F1" }));
    c.ok("generate", json!({}));
    let nc = dir.join("job.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_mounted_machine_still_sets_the_limit() {
    let dir = tmp_dir("cutting-mounted-machine");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("add_setup", json!({}));
    c.ok("load_machine", json!({ "builtin": "Haas VF-2" }));
    c.ok("fit_stock", json!({ "margin": 1.0 }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0600-4FL", "name": "F1" }));
    c.ok("set_work_material", json!({ "material": "aluminium_6061" }));
    let sug = c.ok("suggest_cutting_data", json!({ "operation": "F1" }));
    assert_eq!(sug["rpm"].as_f64(), Some(8_100.0), "{sug}");
    let text = sug.to_string();
    assert!(text.contains("22547 rpm held to the machine's 8100"), "{sug}");
    assert!(!text.contains("default machine"), "{sug}");
    let _ = std::fs::remove_dir_all(&dir);
}
