//! #5176: the MCP `measure` tool - the viewport Measure tool's readings,
//! headless. A plate with a drilled (tessellated) through hole: the gap of
//! its top and bottom faces, the hole's diameter and depth from its wall
//! and its rim, a vertex in world equal to list_features', the WCS moved
//! under the same face, the fallback to world with no work offset, a
//! fixture and the stock picked beside the part, and no change to the
//! document or the History.
//!
//! Gate map (#5176): covers app::pick::measure, app::mcp::measure_tools.
//!
//! Provenance: our own fixtures and assertions; no vendor material.

use std::path::{Path, PathBuf};

use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::mcp::Server;
use serde_json::{Value, json};

const TOP: f64 = 10.0;
const HALF: f64 = 20.0;
const SEGS: usize = 32;
const CX: f64 = 5.0;
const CY: f64 = -3.0;
const R: f64 = 4.0;

/// A `2*HALF` square plate, z 0..TOP, centred on (CX, CY), with a round
/// through hole of radius `R` in [`SEGS`] chords (circle_centre.rs's).
fn holed_plate() -> Mesh {
    let ang = |k: usize| std::f64::consts::TAU * (k % SEGS) as f64 / SEGS as f64;
    let outer = |k: usize, z: f64| {
        let (s, c) = ang(k).sin_cos();
        let m = HALF / c.abs().max(s.abs());
        Point3::new(CX + m * c, CY + m * s, z)
    };
    let inner = |k: usize, z: f64| {
        let (s, c) = ang(k).sin_cos();
        Point3::new(CX + R * c, CY + R * s, z)
    };
    let mut f = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for k in 0..SEGS {
        let n = k + 1;
        quad(outer(k, TOP), outer(n, TOP), inner(n, TOP), inner(k, TOP));
        quad(inner(k, 0.0), inner(n, 0.0), outer(n, 0.0), outer(k, 0.0));
        quad(outer(k, 0.0), outer(n, 0.0), outer(n, TOP), outer(k, TOP));
        quad(inner(k, TOP), inner(n, TOP), inner(n, 0.0), inner(k, 0.0));
    }
    Mesh::from_facets(f)
}

fn write_stl(path: &Path, mesh: &Mesh) {
    let mut s = String::from("solid m\n");
    for t in mesh.facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid m\n");
    std::fs::write(path, s).expect("write stl");
}

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-measure-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

fn call(s: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = s.handle(&msg).expect("a response");
    let r = &reply["result"];
    let err = r["isError"] == json!(true);
    (err, if err { r["content"][0]["text"].clone() } else { r["structuredContent"].clone() })
}

fn ok(s: &mut Server, name: &str, args: Value) -> Value {
    let (err, out) = call(s, name, args);
    assert!(!err, "{name}: {out}");
    out
}

/// A server with `meshes` imported by name (STL files), optionally a setup.
fn server(tag: &str, meshes: &[(&str, Mesh)], with_setup: bool) -> (Server, PathBuf) {
    let dir = tmp_dir(tag);
    let mut s = Server::new();
    s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    for (name, mesh) in meshes {
        let path = dir.join(format!("{name}.stl"));
        write_stl(&path, mesh);
        ok(&mut s, "import_model", json!({ "path": path.display().to_string(), "name": name }));
    }
    if with_setup {
        ok(&mut s, "add_setup", json!({}));
    }
    (s, dir)
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn f3(v: &Value) -> [f64; 3] {
    [num(&v[0]), num(&v[1]), num(&v[2])]
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// The face of `model` whose `facing` is as given and whose world bounds
/// satisfy `on` (min, max), as a pick.
fn face(s: &mut Server, model: &str, facing: &str, on: impl Fn([f64; 3], [f64; 3]) -> bool) -> Value {
    let f = ok(s, "list_features", json!({ "model": model, "kinds": ["faces"] }));
    let hit = f["faces"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["facing"] == json!(facing) && on(f3(&r["bounds"]["min"]), f3(&r["bounds"]["max"])))
        .unwrap_or_else(|| panic!("no {facing} face on {model}: {f}"));
    json!({ "model": model, "id": hit["id"] })
}

fn top(s: &mut Server) -> Value {
    face(s, "plate", "up", |_, hi| near(hi[2], TOP, 1e-9))
}

fn bottom(s: &mut Server) -> Value {
    face(s, "plate", "down", |_, hi| near(hi[2], 0.0, 1e-9))
}

/// The plate's bore wall: the patch whose faces span the hole's radius.
fn wall(s: &mut Server) -> Value {
    let f = ok(s, "list_features", json!({ "model": "plate", "kinds": ["patches"] }));
    let id = f["patches"].as_array().and_then(|p| p.first()).map(|p| p["id"].clone()).expect("the bore wall patch");
    json!({ "model": "plate", "id": id })
}

fn lines(v: &Value) -> String {
    v["lines"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")
}

#[test]
fn mcp_measure_reads_the_gap_between_two_parallel_faces() {
    let (mut s, dir) = server("gap", &[("plate", holed_plate())], true);
    let (t, b) = (top(&mut s), bottom(&mut s));
    let out = ok(&mut s, "measure", json!({ "picks": [t, b] }));
    let pair = &out["pair"];
    assert!(near(num(&pair["gap"]), TOP, 1e-9), "{out}");
    assert!(near(num(&pair["distance"]), TOP, 1e-9), "both centroids sit over the same XY: {out}");
    assert!(near(num(&pair["dx"]), 0.0, 1e-9) && near(num(&pair["dy"]), 0.0, 1e-9), "{out}");
    assert!(near(num(&pair["dz"]).abs(), TOP, 1e-9), "{out}");
    let rows = &out["picks"];
    assert_eq!(rows[0]["kind"], json!("plane"), "{out}");
    assert!(near(num(&rows[0]["height_world"]), TOP, 1e-9) && near(num(&rows[0]["height_wcs"]), TOP, 1e-9), "{out}");
    let zr = &rows[0]["z_range"];
    assert!(near(num(&zr[0]), TOP, 1e-9) && near(num(&zr[1]), TOP, 1e-9), "a level face: {out}");
    let area = (2.0 * HALF).powi(2) - SEGS as f64 / 2.0 * R * R * (std::f64::consts::TAU / SEGS as f64).sin();
    // The import welds vertices on its 1 µm lattice: the area moves by far less than 1e-4 mm².
    assert!(near(num(&rows[0]["area"]), area, 1e-4), "{out} vs {area}");
    assert!(near(num(&rows[1]["height_world"]), 0.0, 1e-9), "{out}");
    // An STL states no tolerance: none is claimed.
    assert_eq!(pair["tolerance"], json!("as_given"), "{out}");
    assert!(lines(pair).contains("gap 10.000 mm") && lines(pair).contains("tolerance not stated"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_reads_a_hole_diameter_and_depth() {
    let (mut s, dir) = server("hole", &[("plate", holed_plate())], true);
    let w = wall(&mut s);
    let out = ok(&mut s, "measure", json!({ "picks": [w] }));
    let r = &out["picks"][0];
    assert_eq!(r["kind"], json!("wall"), "{out}");
    assert!(near(num(&r["diameter"]), 2.0 * R, 1e-6), "{out}");
    assert!(near(num(&r["depth"]), TOP, 1e-9), "{out}");
    let axis = f3(&r["axis"]);
    assert!(near(axis[2].abs(), 1.0, 1e-9), "{out}");
    let c = f3(&r["centre"]);
    assert!(near(c[0], CX, 1e-6) && near(c[1], CY, 1e-6) && near(c[2], TOP / 2.0, 1e-9), "{out}");
    assert!(lines(r).contains("diameter 8.000 mm") && lines(r).contains("depth 10.000 mm"), "{out}");

    // The top rim: a circle of the same diameter, centred on the hole.
    let f = ok(&mut s, "list_features", json!({ "model": "plate", "kinds": ["chains"] }));
    let rim = f["chains"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| {
            c["closed"] == json!(true)
                && near(num(&c["bounds"]["min"][2]), TOP, 1e-9)
                && near(num(&c["bounds"]["max"][0]) - num(&c["bounds"]["min"][0]), 2.0 * R, 1e-6)
        })
        .expect("the top rim chain")
        .clone();
    let out = ok(&mut s, "measure", json!({ "picks": [{ "model": "plate", "id": rim["id"] }] }));
    let r = &out["picks"][0];
    assert_eq!(r["kind"], json!("circle"), "{out}");
    assert!(near(num(&r["diameter"]), 2.0 * R, 1e-6), "{out}");
    let c = f3(&r["centre"]);
    assert!(near(c[0], CX, 1e-6) && near(c[1], CY, 1e-6) && near(c[2], TOP, 1e-9), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_world_matches_list_features() {
    let (mut s, dir) = server("world", &[("plate", holed_plate())], true);
    let f = ok(&mut s, "list_features", json!({ "model": "plate", "kinds": ["vertices"] }));
    let v = f["vertices"].as_array().and_then(|v| v.first()).cloned().expect("a corner");
    let out = ok(&mut s, "measure", json!({ "picks": [{ "model": "plate", "id": v["id"] }], "frame": "world" }));
    assert_eq!(out["part_aligned"], json!(false), "{out}");
    let (a, b) = (f3(&out["picks"][0]["at"]), f3(&v["at"]));
    assert!((0..3).all(|k| near(a[k], b[k], 1e-12)), "{a:?} vs list_features {b:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_follows_the_active_wcs() {
    let (mut s, dir) = server("wcs", &[("plate", holed_plate())], true);
    let t = top(&mut s);
    ok(&mut s, "set_wcs", json!({ "origin": [0.0, 0.0, 0.0] }));
    let first = ok(&mut s, "measure", json!({ "picks": [t.clone()] }));
    assert!(near(num(&first["picks"][0]["height_wcs"]), TOP, 1e-9), "{first}");
    ok(&mut s, "set_wcs", json!({ "origin": [0.0, 0.0, TOP] }));
    let moved = ok(&mut s, "measure", json!({ "picks": [t.clone()] }));
    let r = &moved["picks"][0];
    assert!(near(num(&r["height_wcs"]), 0.0, 1e-9), "the WCS moved up to the face: {moved}");
    assert!(near(num(&r["height_world"]), TOP, 1e-9), "world did not move: {moved}");
    assert!(near(num(&r["z_range"][0]), 0.0, 1e-9) && near(num(&r["z_range"][1]), 0.0, 1e-9), "{moved}");
    let world = ok(&mut s, "measure", json!({ "picks": [t], "frame": "world" }));
    assert_eq!(world["picks"][0]["centroid"], first["picks"][0]["centroid"], "world ignores the WCS");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_without_a_wcs_falls_back_to_world_by_name() {
    let (mut s, dir) = server("nowcs", &[("plate", holed_plate())], false);
    let job = ok(&mut s, "get_job", json!({}));
    let placed: Vec<&Value> = job["setups"].as_array().into_iter().flatten().map(|s| &s["wcs"]["placed"]).collect();
    assert!(!placed.is_empty() && placed.iter().all(|p| **p == json!(false)), "this case needs no work offset placed: {job}");
    let t = top(&mut s);
    let out = ok(&mut s, "measure", json!({ "picks": [t] }));
    assert_eq!(out["wcs"], Value::Null, "{out}");
    let notes = out["notes"].to_string();
    assert!(notes.contains("no work offset is placed - WCS readings equal world"), "{out}");
    let r = &out["picks"][0];
    assert_eq!(r["height_wcs"], r["height_world"], "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_reads_a_fixture_and_the_stock() {
    let jaw = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0));
    let (mut s, dir) = server("fixture", &[("plate", holed_plate()), ("jaw", jaw)], false);
    // The stock: a box z 0..12, so its top stands 2 above the plate's.
    ok(&mut s, "set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 12.0 } }));
    ok(&mut s, "add_setup", json!({}));
    // The jaw's -X face at X 40; the plate's +X side at CX + HALF = 25.
    ok(&mut s, "move_model", json!({ "name": "jaw", "position": [40.0, 0.0, 0.0] }));
    ok(&mut s, "add_fixture", json!({ "model": "jaw" }));
    let plate_side = face(&mut s, "plate", "side", |lo, hi| near(lo[0], CX + HALF, 1e-9) && near(hi[0], CX + HALF, 1e-9));
    let jaw_side = face(&mut s, "jaw", "side", |lo, hi| near(lo[0], 40.0, 1e-9) && near(hi[0], 40.0, 1e-9));
    let out = ok(&mut s, "measure", json!({ "picks": [plate_side, jaw_side] }));
    assert!(near(num(&out["pair"]["gap"]), 40.0 - (CX + HALF), 1e-9), "{out}");

    let stock_top = face(&mut s, "Stock", "up", |_, hi| near(hi[2], 12.0, 1e-9));
    let t = top(&mut s);
    let out = ok(&mut s, "measure", json!({ "picks": [t, stock_top] }));
    assert!(near(num(&out["pair"]["gap"]), 12.0 - TOP, 1e-9), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_changes_nothing() {
    let (mut s, dir) = server("nothing", &[("plate", holed_plate())], true);
    let (t, b, w) = (top(&mut s), bottom(&mut s), wall(&mut s));
    ok(&mut s, "set_wcs", json!({ "origin": [1.0, 2.0, 3.0] }));
    ok(&mut s, "set_wcs", json!({ "origin": [4.0, 5.0, 6.0] }));
    let before = ok(&mut s, "get_job", json!({})).to_string();
    ok(&mut s, "measure", json!({ "picks": [t.clone(), b] }));
    ok(&mut s, "measure", json!({ "picks": [w], "frame": "world" }));
    let after_measure = ok(&mut s, "measure", json!({ "picks": [t.clone()] }));
    assert!(near(num(&after_measure["picks"][0]["height_wcs"]), TOP - 6.0, 1e-9), "{after_measure}");
    assert_eq!(ok(&mut s, "get_job", json!({})).to_string(), before, "a measure changes no document");
    // The last History step is still the second set_wcs: one undo puts
    // the first origin back (a measure step would have been undone instead).
    ok(&mut s, "undo", json!({}));
    let back = ok(&mut s, "measure", json!({ "picks": [t] }));
    assert!(near(num(&back["picks"][0]["height_wcs"]), TOP - 3.0, 1e-9), "{back}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_refuses_bad_picks_by_name() {
    let (mut s, dir) = server("refuse", &[("plate", holed_plate())], true);
    let t = top(&mut s);
    let refused = |s: &mut Server, args: Value, word: &str| {
        let (err, msg) = call(s, "measure", args);
        assert!(err && msg.as_str().is_some_and(|m| m.contains(word)), "{word}: {msg}");
    };
    refused(&mut s, json!({ "picks": [] }), "one or two");
    refused(&mut s, json!({ "picks": [t.clone(), t.clone(), t.clone()] }), "one or two");
    refused(&mut s, json!({ "picks": [{ "model": "nope", "id": t["id"] }] }), "nope");
    refused(&mut s, json!({ "picks": [{ "model": "plate", "id": "face:zz" }] }), "bad feature id");
    refused(&mut s, json!({ "picks": [t], "frame": "machine" }), "\"frame\"");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_measure_text_follows_the_document_unit() {
    let (mut s, dir) = server("inch", &[("plate", holed_plate())], true);
    let (t, b) = (top(&mut s), bottom(&mut s));
    ok(&mut s, "set_units", json!({ "unit": "inch" }));
    let out = ok(&mut s, "measure", json!({ "picks": [t, b] }));
    assert!(near(num(&out["pair"]["gap"]), TOP, 1e-9), "numbers stay mm: {out}");
    assert!(lines(&out["pair"]).contains("gap 0.39370 in"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
