//! #9466: `add_operation` and `edit_operation` accept a Bore patch that
//! states a listed default (`helical: false`, `spring_pass: false`,
//! `entry: "plunge"`) - the file form leaves those keys out, and the patch
//! check read the missing key as an unknown field. A stated default keeps
//! the params and the posted program byte-identical; `spring_pass: true`
//! without the helical strategy is refused for its real reason, and a key
//! the Bore does not have is still refused as unknown.
//! Provenance: our own operation parameter and its MCP patch contract.
//!
//! Gate map: covers app::mcp (edit_operation, add_operation),
//! app::commands::operation::params_patch (bore_defaults).

use crate::{Client, tmp_dir};
use serde_json::{Value, json};

const TOOL: &str = "EM-0600-4FL";

/// A 40 mm disc, 10 tall, with a blind bore 6 deep from its top, as ASCII
/// STL (the bore suites' 16-sided revolve). The 16-gon's flats stand just
/// outside the 10 mm hole that the Bore cuts.
fn write_disc_stl(path: &std::path::Path) {
    let m = crate::common::bore::revolve(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (5.2, 10.0), (5.2, 4.0), (0.0, 4.0)]);
    let mut s = String::from("solid disc\n");
    for t in m.facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid disc\n");
    std::fs::write(path, s).expect("write stl");
}

/// The disc with stock fitted, the 6 mm end mill, and the hole list of
/// its bore (read from a hole-pattern Bore, then that op deleted).
fn client() -> (Client, Value) {
    let dir = tmp_dir("bore-defaults-model");
    let stl = dir.join("disc.stl");
    write_disc_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("add_setup", json!({}));
    c.ok("fit_stock", json!({ "margin": 1.0 }));
    let _ = std::fs::remove_dir_all(&dir);
    c.ok("add_tool", json!({ "catalog": TOOL }));
    c.ok("add_hole_pattern", json!({
        "kind": "Bore", "tool": TOOL, "name": "SEED",
        "pattern": { "points": [[0.0, 0.0]] }, "diameter": 10.0, "depth": 6.0, "top": 10.0
    }));
    let holes = c.ok("get_job", json!({}))["operations"][0]["params"]["bore"]["holes"].clone();
    assert!(holes.as_array().is_some_and(|h| h.len() == 1), "{holes}");
    c.ok("delete_operation", json!({ "name": "SEED" }));
    (c, holes)
}

fn with_holes(holes: &Value, params: &Value) -> Value {
    let mut p = params.clone();
    p["holes"] = holes.clone();
    // A helix pitch the 15 deg descent law allows in this hole.
    p["stepdown"] = json!(1.0);
    p
}

/// A client with one Bore `B1` added with `params` beside its holes.
fn bore(params: &Value) -> Client {
    let (mut c, holes) = client();
    c.ok("add_operation", json!({ "kind": "Bore", "tool": TOOL, "name": "B1", "params": with_holes(&holes, params) }));
    c
}

fn bore_params(c: &mut Client) -> Value {
    c.ok("get_job", json!({}))["operations"][0]["params"].clone()
}

/// The Fanuc program of the job, as posted.
fn program(c: &mut Client, tag: &str) -> String {
    let generated = c.ok("generate", json!({}));
    if generated["generated"][0]["status"] != json!("ok") {
        let op = c.ok("get_job", json!({}))["operations"][0].clone();
        panic!("{generated}\n{op}");
    }
    let dir = tmp_dir(tag);
    let nc = dir.join("bore.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = std::fs::read_to_string(&nc).expect("the program was written");
    let _ = std::fs::remove_dir_all(&dir);
    text
}

#[test]
fn add_operation_accepts_the_bore_listed_defaults_and_posts_the_same_program() {
    let rings = json!({});
    let helix = json!({ "helical": true });
    for (stated, plain) in [
        (json!({ "spring_pass": false }), &rings),
        (json!({ "entry": "plunge" }), &rings),
        (json!({ "helical": false, "spring_pass": false, "entry": "plunge" }), &rings),
        (json!({ "helical": true, "spring_pass": false }), &helix),
        (json!({ "helical": true, "entry": "plunge" }), &helix),
    ] {
        let mut a = bore(&stated);
        let mut b = bore(plain);
        assert_eq!(bore_params(&mut a), bore_params(&mut b), "{stated}: a stated default is the key left out");
        assert_eq!(program(&mut a, "bore-default-a"), program(&mut b, "bore-default-b"), "{stated}: the same program");
    }
}

#[test]
fn edit_operation_accepts_the_bore_listed_defaults_and_changes_nothing() {
    for (start, stated) in [
        (json!({}), json!({ "spring_pass": false })),
        (json!({}), json!({ "entry": "plunge" })),
        (json!({}), json!({ "helical": false, "spring_pass": false, "entry": "plunge" })),
        (json!({ "helical": true }), json!({ "entry": "plunge" })),
        (json!({ "helical": true }), json!({ "spring_pass": false })),
    ] {
        let mut c = bore(&start);
        let before = bore_params(&mut c);
        let before_nc = program(&mut c, "bore-edit-before");
        c.ok("edit_operation", json!({ "name": "B1", "params": stated }));
        assert_eq!(bore_params(&mut c), before, "{start} + {stated}: a stated default changes nothing");
        assert_eq!(program(&mut c, "bore-edit-after"), before_nc, "{start} + {stated}: the same program");
    }
}

#[test]
fn edit_back_to_a_plunge_entry_posts_the_program_of_a_fresh_plunge_bore() {
    let mut c = bore(&json!({ "entry": "helix" }));
    c.ok("edit_operation", json!({ "name": "B1", "params": { "entry": "plunge" } }));
    let mut fresh = bore(&json!({}));
    assert_eq!(bore_params(&mut c), bore_params(&mut fresh), "plunge is the default entry");
    assert_eq!(program(&mut c, "bore-replunge"), program(&mut fresh, "bore-fresh"));
}

#[test]
fn bore_non_default_values_keep_their_meaning_and_their_refusals() {
    // A spring pass with the helix is a real field: it changes the program.
    let mut spring = bore(&json!({ "helical": true, "spring_pass": true }));
    let mut helix = bore(&json!({ "helical": true }));
    assert_eq!(bore_params(&mut spring)["bore"]["spring_pass"], json!(true));
    assert_ne!(program(&mut spring, "bore-spring"), program(&mut helix, "bore-helix"), "the spring pass is cut");

    // Without the helix the spring pass is refused by its real reason.
    let (mut c, holes) = client();
    let before = c.ok("get_job", json!({}));
    for params in [json!({ "spring_pass": true }), json!({ "spring_pass": true, "entry": "helix" })] {
        let msg = c.refused("add_operation", json!({ "kind": "Bore", "tool": TOOL, "name": "B2", "params": with_holes(&holes, &params) }));
        assert!(msg.contains("spring_pass") && msg.contains("helical"), "{params}: {msg}");
        assert!(!msg.contains("unknown field"), "{params}: {msg}");
        assert_eq!(c.ok("get_job", json!({})), before, "{params}: a refused add creates nothing");
    }
    let mut c = bore(&json!({}));
    let before = bore_params(&mut c);
    let msg = c.refused("edit_operation", json!({ "name": "B1", "params": { "spring_pass": true } }));
    assert!(msg.contains("helical") && !msg.contains("unknown field"), "{msg}");
    let mut h = bore(&json!({ "helical": true, "spring_pass": true }));
    let msg = h.refused("edit_operation", json!({ "name": "B1", "params": { "helical": false, "spring_pass": true } }));
    assert!(msg.contains("helical") && !msg.contains("unknown field"), "{msg}");
    assert_eq!(bore_params(&mut c), before, "a refused edit changes nothing");

    // A key the Bore does not have is still an unknown field.
    for params in [json!({ "spring_pas": false }), json!({ "entri": "plunge" })] {
        let msg = c.refused("edit_operation", json!({ "name": "B1", "params": params }));
        assert!(msg.contains("unknown field"), "{params}: {msg}");
    }
    assert_eq!(bore_params(&mut c), before, "a refused edit changes nothing");
}
