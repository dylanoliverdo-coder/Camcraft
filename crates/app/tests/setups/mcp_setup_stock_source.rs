//! `set_setup_stock_source` MCP round-trip (moved out of `mcp_setup.rs` to keep it under its line budget).
//! Provenance: existing test from `crates/app/tests/mcp_setup.rs`.

use super::Client;
use serde_json::{Value, json};

#[test]
fn set_setup_stock_source_sets_undoes_refuses_and_reports_in_job_and_add_setup() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    let s1 = c.ok("add_setup", json!({ "name": "S1" }));
    assert_eq!(s1["stock_source"], Value::Null, "{s1}");
    assert_eq!(s1["stock_source_description"], Value::Null, "{s1}");

    let s2 = c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
    assert_eq!(s2["stock_source"], json!("own"), "{s2}");
    assert_eq!(s2["stock_source_description"], json!("Its own stock"), "{s2}");

    let job = c.ok("get_job", json!({}));
    assert_eq!(job["setups"][0]["stock_source"], Value::Null);
    assert_eq!(job["setups"][1]["stock_source"], json!("own"));
    assert_eq!(job["setups"][1]["stock_source_description"], json!("Its own stock"));

    let r = c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": "from_previous" }));
    assert_eq!(r["setup"], json!("S2"));
    assert_eq!(r["stock_source"], json!("from_previous"));
    assert_eq!(r["stock_source_description"], json!("What S1 leaves behind"));
    assert_eq!(c.ok("get_job", json!({}))["setups"][1]["stock_source"], json!("from_previous"));

    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["setups"][1]["stock_source"], json!("own"));
    c.ok("redo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["setups"][1]["stock_source"], json!("from_previous"));

    let e = c.refused("set_setup_stock_source", json!({ "setup": "S1", "source": "from_previous" }));
    assert!(e.contains("first setup"), "{e}");
    let e = c.refused("set_setup_stock_source", json!({ "setup": "S2", "source": "from_previous" }));
    assert!(e.contains("already uses"), "{e}");
    let e = c.refused("set_setup_stock_source", json!({ "setup": "Nope", "source": "own" }));
    assert!(e.contains("Nope"), "{e}");
    let e = c.refused("set_setup_stock_source", json!({ "setup": "S2", "source": "bad" }));
    assert!(e.contains("own") && e.contains("from_previous"), "{e}");
}
