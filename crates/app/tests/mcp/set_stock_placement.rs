//! MCP `set_stock` keeps where the setup's stock sits (#5949). An agent
//! that fitted the stock to a part off the origin (`fit_stock`) and then
//! restated the same box (`set_stock`) had the stock put back at the
//! origin, beside the part: every later generate, verify and simulation
//! read a stock that did not hold the part. A box or cylinder now keeps
//! the stock's placement; `origin` places it; a setup with no stock starts
//! at the origin, as before; a stock from a model still sits on its model.
//!
//! Provenance: our own fixture (a 40 x 20 x 8 block at X 10..50,
//! Y 5..25, Z 0..8, written by the test); no vendor material consulted.
//!
//! Gate map: in the `mcp` suite (crates/app/tests/mcp.rs); covers
//! app::mcp (stock_tools::set_stock, tools::s_stock).

use serde_json::{Value, json};

use camcraft_app::geometry::{Point3, cube};
use camcraft_app::mcp::Server;

fn call(server: &mut Server, id: i64, name: &str, args: Value) -> Result<Value, String> {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a response");
    let result = &reply["result"];
    if result["isError"] == json!(true) {
        Err(result["content"][0]["text"].as_str().unwrap_or_default().to_owned())
    } else {
        Ok(result["structuredContent"].clone())
    }
}

/// A 40 x 20 x 8 block off the origin as ASCII STL (X 10..50, Y 5..25, Z 0..8).
fn block_stl(tag: &str) -> std::path::PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-set-stock-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("block.stl");
    let mut s = String::from("solid block\n");
    for t in cube(Point3::new(10.0, 5.0, 0.0), Point3::new(50.0, 25.0, 8.0)).facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid block\n");
    std::fs::write(&path, s).expect("write stl");
    path
}

fn bounds(s: &mut Server, id: i64) -> Value {
    let job = call(s, id, "get_job", json!({})).expect("job");
    job["setups"][0]["stock_bounds"].clone()
}

fn near(a: &Value, b: [[f64; 3]; 2]) -> bool {
    let got = |k: &str, i: usize| a[k][i].as_f64().unwrap_or(f64::NAN);
    (0..3).all(|i| (got("min", i) - b[0][i]).abs() < 1e-6 && (got("max", i) - b[1][i]).abs() < 1e-6)
}

#[test]
fn set_stock_after_fit_stock_keeps_the_fitted_placement() {
    let stl = block_stl("fit");
    let mut s = Server::new();
    call(&mut s, 1, "import_model", json!({ "path": stl.display().to_string() })).expect("import");
    let first = call(&mut s, 2, "set_stock", json!({ "box": { "dx": 40.0, "dy": 20.0, "dz": 8.0 } })).expect("stock");
    let origin_box = [[-20.0, -10.0, 0.0], [20.0, 10.0, 8.0]];
    assert!(near(&bounds(&mut s, 3), origin_box), "{}", bounds(&mut s, 3));
    let fitted = call(&mut s, 4, "fit_stock", json!({ "margin": 0.0 })).expect("fit");
    assert_eq!(fitted["stock"], json!({ "box": { "dx": 40.0, "dy": 20.0, "dz": 8.0 } }), "{fitted}");
    let part_box = [[10.0, 5.0, 0.0], [50.0, 25.0, 8.0]];
    assert!(near(&bounds(&mut s, 5), part_box), "fit_stock wraps the part: {}", bounds(&mut s, 5));
    // The agent's sequence: the same box restated after the fit.
    let again = call(&mut s, 6, "set_stock", json!({ "box": { "dx": 40.0, "dy": 20.0, "dz": 8.0 } })).expect("stock");
    assert!(near(&bounds(&mut s, 7), part_box), "set_stock keeps the fitted placement: {again} {}", bounds(&mut s, 7));
    // The reply names the placement used (checked after the geometry, so old code fails on the bug itself).
    assert_eq!(first["origin"], json!([0.0, 0.0, 0.0]), "no stock yet: the origin, as before: {first}");
    assert_eq!(again["origin"], json!([30.0, 15.0, 0.0]), "{again}");
    // A bigger box grows about the same bottom-centre.
    call(&mut s, 8, "set_stock", json!({ "box": { "dx": 44.0, "dy": 24.0, "dz": 10.0 } })).expect("stock");
    assert!(near(&bounds(&mut s, 9), [[8.0, 3.0, 0.0], [52.0, 27.0, 10.0]]), "{}", bounds(&mut s, 9));
    // `origin` places it; one undo puts back the kept placement.
    let placed = call(&mut s, 10, "set_stock", json!({ "box": { "dx": 40.0, "dy": 20.0, "dz": 8.0 }, "origin": [0.0, 0.0, -2.0] }))
        .expect("stock at an origin");
    assert_eq!(placed["origin"], json!([0.0, 0.0, -2.0]), "{placed}");
    assert!(near(&bounds(&mut s, 11), [[-20.0, -10.0, -2.0], [20.0, 10.0, 6.0]]), "{}", bounds(&mut s, 11));
    call(&mut s, 12, "undo", json!({})).expect("undo");
    assert!(near(&bounds(&mut s, 13), [[8.0, 3.0, 0.0], [52.0, 27.0, 10.0]]), "{}", bounds(&mut s, 13));
    let _ = std::fs::remove_dir_all(stl.parent().expect("dir"));
}

#[test]
fn origin_is_refused_for_a_stock_from_a_model_and_must_be_three_numbers() {
    let stl = block_stl("refuse");
    let mut s = Server::new();
    call(&mut s, 1, "import_model", json!({ "path": stl.display().to_string() })).expect("import");
    let job = call(&mut s, 2, "get_job", json!({})).expect("job");
    let model = job["models"][0]["name"].as_str().unwrap_or("block").to_owned();
    let err = call(&mut s, 3, "set_stock", json!({ "from_model": model, "origin": [0.0, 0.0, 0.0] })).expect_err("refused");
    assert!(err.contains("sits on its model"), "{err}");
    let short = call(&mut s, 4, "set_stock", json!({ "box": { "dx": 1.0, "dy": 1.0, "dz": 1.0 }, "origin": [0.0, 0.0] }))
        .expect_err("refused");
    assert!(short.contains("origin"), "{short}");
    // A box after a stock from a model starts at the origin, as before:
    // the model stock's placement point is no bottom-centre.
    call(&mut s, 5, "set_stock", json!({ "from_model": model })).expect("model stock");
    let boxed = call(&mut s, 6, "set_stock", json!({ "box": { "dx": 40.0, "dy": 20.0, "dz": 8.0 } })).expect("box");
    assert_eq!(boxed["origin"], json!([0.0, 0.0, 0.0]), "{boxed}");
    assert!(near(&bounds(&mut s, 7), [[-20.0, -10.0, 0.0], [20.0, 10.0, 8.0]]), "{}", bounds(&mut s, 7));
    let _ = std::fs::remove_dir_all(stl.parent().expect("dir"));
}
