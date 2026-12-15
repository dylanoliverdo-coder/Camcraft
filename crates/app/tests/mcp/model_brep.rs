//! #6594: `model_brep`, the read-only readout of the B-rep face table of a
//! STEP model: a box reads as six planes and twelve lines, the public
//! interface plate tiles its 117k facets with cylinders and passes the
//! vertex check, an STL answers `has_table: false` with the reason, and an
//! unknown model is refused by name. The readout changes nothing.
//! Provenance: our own pins; `box.step`, `cube.stl` and the interface plate
//! are the repo's own fixtures.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::{Path, PathBuf};

use super::Client;
use serde_json::{Value, json};

fn fixture(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(rel);
    p.display().to_string()
}

fn brep_of(file: &str) -> Value {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(file), "name": "part" }));
    c.ok("model_brep", json!({ "model": "part" }))
}

#[test]
fn a_step_box_reads_as_six_planes_and_twelve_lines() {
    let b = brep_of("box.step");
    assert_eq!(b["has_table"], json!(true), "{b}");
    assert_eq!(b["tiles"], json!(true));
    assert_eq!(b["facets"], json!(12));
    assert_eq!(b["faces"], json!(6));
    assert_eq!(b["faces_by_surface"], json!({ "plane": 6 }));
    assert_eq!(b["edges"], json!(12));
    assert_eq!(b["edges_by_curve"], json!({ "line": 12 }));
    assert_eq!(b["seams"], json!(0));
    assert_eq!(b["vertex_check"], json!("ok"));
    assert_eq!(b["bodies"], json!([{ "kind": "solid", "facets": 12, "faces": 6, "edges": 12 }]));
    assert!(b["chord_mm"].as_f64().is_some_and(|c| c > 0.0), "{b}");
    // #6594 (O4): every edge of the clean box has its measured gap, near zero.
    let g = &b["edge_gap_mm"];
    assert_eq!(g["all"]["measured"], json!(12), "{g}");
    assert_eq!(g["all"]["not_measured"], json!(0), "{g}");
    assert_eq!(g["by_curve"]["line"]["measured"], json!(12), "{g}");
    assert!(g["all"]["max"].as_f64().is_some_and(|m| (0.0..1e-3).contains(&m)), "{g}");
}

#[test]
fn the_interface_plate_tiles_its_facets_and_keeps_its_cylinders() {
    let b = brep_of("plate/interface_plate_y.step");
    // The measured readout that the later slices read their budgets from.
    eprintln!("model_brep of the plate: {b:#}");
    assert_eq!(b["has_table"], json!(true), "{b}");
    assert_eq!(b["tiles"], json!(true), "the table tiles the facets: {b}");
    assert!(b["facets"].as_u64().is_some_and(|n| n > 100_000), "{b}");
    assert!(b["faces_by_surface"]["cylinder"].as_u64().is_some_and(|n| n > 0), "the plate has cylinder faces: {b}");
    assert_eq!(b["vertex_check"], json!("ok"), "every vertex lies on its face: {b}");
    assert_eq!(b["bodies"].as_array().map(Vec::len), Some(1), "{b}");
    // #6594 (O4): the plate's line and circle edges carry a measured gap,
    // under the 0.01 mm that the file states for each of them.
    let g = &b["edge_gap_mm"];
    let all = &g["all"];
    assert_eq!(all["measured"].as_u64().zip(all["not_measured"].as_u64()).map(|(m, n)| m + n), b["edges"].as_u64(), "{g}");
    for kind in ["line", "circle"] {
        let row = &g["by_curve"][kind];
        assert!(row["measured"].as_u64().is_some_and(|n| n > 0), "{kind}: {g}");
        assert!(row["max"].as_f64().is_some_and(|m| (0.0..0.01).contains(&m)), "{kind}: {g}");
    }
}

#[test]
fn an_stl_has_no_table_and_says_why() {
    let b = brep_of("cube.stl");
    assert_eq!(b["has_table"], json!(false), "{b}");
    assert!(b["reason"].as_str().is_some_and(|r| r.contains("no B-rep face table")), "{b}");
    assert!(b.get("faces").is_none() && b.get("edge_gap_mm").is_none(), "no table, no counts: {b}");
}

/// #6594: the edges of a sheet are not measured, and the readout counts
/// them as such, with no largest gap.
#[test]
fn a_sheets_edges_read_as_not_measured() {
    let text = std::fs::read_to_string(fixture("box.step")).expect("box.step");
    let sheet = text
        .replace("#16 = MANIFOLD_SOLID_BREP('', #17);", "#16 = SHELL_BASED_SURFACE_MODEL('', (#17));")
        .replace("#17 = CLOSED_SHELL('', (#18, #25, #32, #39, #46, #53));", "#17 = OPEN_SHELL('', (#18, #25, #32, #39, #46));");
    assert_ne!(sheet, text, "fixture layout changed");
    let dir = std::env::temp_dir().join(format!("camcraft-6594-sheet-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("box_sheet.step");
    std::fs::write(&path, sheet).expect("write the sheet");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": path.display().to_string(), "name": "part" }));
    let b = c.ok("model_brep", json!({ "model": "part" }));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(b["has_table"], json!(true), "{b}");
    let g = &b["edge_gap_mm"]["all"];
    assert_eq!(g["measured"], json!(0), "{b}");
    assert_eq!(g["not_measured"], b["edges"], "{b}");
    assert!(b["edges"].as_u64().is_some_and(|n| n > 0), "{b}");
    assert_eq!(g["max"], json!(null), "{b}");
}

#[test]
fn an_unknown_model_is_refused_by_name_and_nothing_is_written() {
    let mut c = Client::new();
    let why = c.refused("model_brep", json!({ "model": "nothing" }));
    assert!(why.contains("no model named"), "{why}");
}
