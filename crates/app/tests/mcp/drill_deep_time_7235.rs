//! #7235: the cut time of a deep (G83) drill cycle counts only the fed
//! depth of each hole. The control returns to the depth already cut at
//! rapid between pecks, so the estimate must not count that re-approach
//! as feed from R.
//! Gate map: camcraft_app::tool_list (tally), camcraft_app::op_time,
//! camcraft_app::mcp::job (est_cut_s).
//! Provenance: our own test over the MCP drill surface; G83 is the
//! RS-274/NGC deep-hole peck cycle (feed only below the depth already
//! cut, rapid out to R and back down).

use crate::{tmp_dir, write_bored_disc_stl, Client};
use serde_json::json;

/// The number after `letter` in a block, if the block has that word.
fn word(line: &str, letter: char) -> Option<f64> {
    line.split_whitespace().find_map(|w| w.strip_prefix(letter).and_then(|v| v.parse().ok()))
}

/// Feed seconds of the posted G83 holes: (R - Z) / F for each hole of a
/// cycle (the G83 block and each XY block until G80), plus a P dwell.
fn g83_feed_secs(text: &str) -> (f64, usize) {
    let (mut secs, mut holes) = (0.0, 0usize);
    let mut cur: Option<(f64, f64, f64, f64)> = None;
    for line in text.lines() {
        let has = |w: &str| line.split_whitespace().any(|t| t == w);
        if has("G80") {
            cur = None;
            continue;
        }
        if has("G83") {
            let (r, z, f) = (word(line, 'R'), word(line, 'Z'), word(line, 'F'));
            let p = word(line, 'P').map_or(0.0, |ms| ms / 1000.0);
            cur = match (r, z, f) {
                (Some(r), Some(z), Some(f)) => Some((r, z, f, p)),
                _ => panic!("a G83 block without R, Z or F: {line}"),
            };
        }
        if let Some((r, z, f, p)) = cur
            && (word(line, 'X').is_some() || word(line, 'Y').is_some())
        {
            secs += 60.0 * (r - z) / f + p;
            holes += 1;
        }
    }
    (secs, holes)
}

#[test]
fn a_deep_cycle_counts_only_the_fed_depth_of_each_hole() {
    let dir = tmp_dir("drill-deep-time-7235");
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0400", "source": "disc", "name": "D1" }));
    c.ok("detect_holes", json!({ "name": "D1" }));
    // A 6 mm deep blind hole on a 4 mm drill: Deep pecks one diameter,
    // so the hole takes more than one peck.
    c.ok("edit_operation", json!({ "name": "D1", "params": { "cycle": "deep" } }));
    c.ok("generate", json!({ "name": "D1" }));
    let nc = dir.join("deep.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = std::fs::read_to_string(&nc).expect("deep program");
    let (want, holes) = g83_feed_secs(&text);
    assert!(holes > 0 && want > 0.0, "no G83 hole posted:\n{text}");

    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "D1")).cloned().expect("D1");
    let got = op["est_cut_s"].as_f64().expect("est_cut_s");
    assert!(
        (got - want).abs() <= 0.02 * want + 0.05,
        "est_cut_s {got:.3} s, the posted G83 feeds {want:.3} s over {holes} hole(s):\n{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
