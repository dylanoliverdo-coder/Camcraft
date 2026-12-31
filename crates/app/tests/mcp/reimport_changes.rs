//! #3915, for #3814: `import_model` with a name that a model already has
//! answers with `changes`: for the faces, the welded faces (patches) and the
//! edge chains, how many ids the update carried, added and lost, and the
//! window's one-line phrase. A first import has no `changes`.
//! Provenance: our own tests over our own tools; the boxes are written by
//! the test.
//!
//! Gate map: covers app::mcp (reimport_changes, tools import_model),
//! app::model_source (linked_models_at), app::script::model_import,
//! camcraft_geometry::geometry::revision.

use super::{Client, tmp_dir};
use serde_json::{Value, json};
use crate::common::solid_part::{circle, plate};
use std::path::Path;

/// A 40 x 40 box `dz` high as ASCII STL, z from 0, wound outward.
fn write_box(path: &Path, dz: f64) -> String {
    let v = |i: usize| -> [f64; 3] {
        [
            if i & 1 == 0 { -20.0 } else { 20.0 },
            if i & 2 == 0 { -20.0 } else { 20.0 },
            if i & 4 == 0 { 0.0 } else { dz },
        ]
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut s = String::from("solid box\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for i in tri {
                let p = v(i);
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid box\n");
    std::fs::write(path, s).expect("write stl");
    path.display().to_string()
}

/// The id totals `list_features` gives for `part`.
fn totals(c: &mut Client) -> (u64, u64) {
    let f = c.ok("list_features", json!({ "model": "part", "kinds": ["faces", "patches"] }));
    (f["faces_total"].as_u64().expect("faces_total"), f["patches_total"].as_u64().expect("patches_total"))
}

fn count(changes: &Value, domain: &str, key: &str) -> u64 {
    changes[domain][key].as_u64().unwrap_or_else(|| panic!("changes.{domain}.{key} is a count: {changes}"))
}

#[test]
fn a_first_import_answers_with_no_changes() {
    let dir = tmp_dir("reimport-first");
    let mut c = Client::new();
    let out = c.ok("import_model", json!({ "path": write_box(&dir.join("part.stl"), 15.0) }));
    assert_eq!(out["model"], json!("part"), "{out}");
    assert!(out.get("changes").is_none(), "a new model has nothing to compare: {out}");
    // A second model under another name is a first import too.
    let other = c.ok("import_model", json!({ "path": write_box(&dir.join("other.stl"), 25.0) }));
    assert!(other.get("changes").is_none(), "{other}");
}

#[test]
fn an_update_counts_what_moved_in_each_domain() {
    let dir = tmp_dir("reimport-moved");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": write_box(&dir.join("part.stl"), 15.0), "name": "part" }));
    let (old_faces, old_patches) = totals(&mut c);
    // A taller box under the same name: the top and the four sides move.
    let out = c.ok("import_model", json!({ "path": write_box(&dir.join("tall.stl"), 25.0), "name": "part" }));
    let ch = &out["changes"];
    assert!(ch.is_object(), "an update answers with changes: {out}");
    let (new_faces, new_patches) = totals(&mut c);
    // The counts come from the two id sets: carried + missing is the old
    // set, carried + added is the new one.
    assert_eq!(count(ch, "faces", "carried") + count(ch, "faces", "missing"), old_faces, "{ch}");
    assert_eq!(count(ch, "faces", "carried") + count(ch, "faces", "added"), new_faces, "{ch}");
    assert_eq!(count(ch, "patches", "carried") + count(ch, "patches", "missing"), old_patches, "{ch}");
    assert_eq!(count(ch, "patches", "carried") + count(ch, "patches", "added"), new_patches, "{ch}");
    assert!(count(ch, "faces", "added") > 0 && count(ch, "faces", "missing") > 0, "the top face moved: {ch}");
    for key in ["carried", "added", "missing"] {
        count(ch, "chains", key);
    }
    let summary = ch["summary"].as_str().unwrap_or_default();
    assert!(summary.ends_with("changed") && summary.contains("face"), "the window's phrase: {ch}");
    // The rest of the answer is as before.
    assert_eq!(out["model"], json!("part"), "{out}");
    assert!(out["facets"].as_u64().is_some_and(|n| n > 0), "{out}");
}

/// #7193: the old linked file is gone (the mesh is in the project). An
/// update by name from a new, existing file relinks the model to that file,
/// and `changes` compares against the mesh in the project.
#[test]
fn an_update_by_name_relinks_when_the_old_source_file_is_gone() {
    let dir = tmp_dir("reimport-old-source-gone");
    let mut c = Client::new();
    let old = dir.join("part.stl");
    c.ok("import_model", json!({ "path": write_box(&old, 15.0), "name": "part" }));
    let (old_faces, _) = totals(&mut c);
    std::fs::remove_file(&old).expect("remove the old linked source");
    let tall = write_box(&dir.join("tall.stl"), 25.0);
    let out = c.ok("import_model", json!({ "path": tall, "name": "part" }));
    assert_eq!(out["model"], json!("part"), "{out}");
    let ch = &out["changes"];
    assert_eq!(count(ch, "faces", "carried") + count(ch, "faces", "missing"), old_faces, "{ch}");
    assert!(count(ch, "faces", "added") > 0, "the top face moved: {ch}");
    let job = c.ok("get_job", json!({}));
    let rows = job["models"].as_array().expect("models");
    assert_eq!(rows.len(), 1, "an update, not a new model: {job}");
    assert_eq!(rows[0]["source"]["path"], json!(tall), "relinked to the new file: {job}");
}

#[test]
fn the_same_file_again_carries_every_id() {
    let dir = tmp_dir("reimport-same");
    let mut c = Client::new();
    let path = write_box(&dir.join("part.stl"), 15.0);
    c.ok("import_model", json!({ "path": path }));
    let (faces, _) = totals(&mut c);
    // No name: the file stem names the same model, so this is an update.
    let out = c.ok("import_model", json!({ "path": path }));
    let ch = &out["changes"];
    assert_eq!(count(ch, "faces", "carried"), faces, "{ch}");
    for domain in ["faces", "patches", "chains"] {
        assert_eq!(count(ch, domain, "added"), 0, "{domain}: {ch}");
        assert_eq!(count(ch, domain, "missing"), 0, "{domain}: {ch}");
    }
    assert_eq!(ch["summary"], json!("geometry unchanged"), "{ch}");
}

#[test]
fn a_refused_update_answers_with_no_changes() {
    let dir = tmp_dir("reimport-refused");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": write_box(&dir.join("part.stl"), 15.0) }));
    let bad = dir.join("broken.stl");
    std::fs::write(&bad, "solid nothing\nendsolid nothing\n").expect("write stl");
    // The refusal is the importer's, by name; the model keeps its geometry.
    let why = c.refused("import_model", json!({ "path": bad.display().to_string(), "name": "part" }));
    assert!(!why.is_empty());
    let (faces, _) = totals(&mut c);
    assert!(faces > 0, "the model is as it was");
}

/// A SolidCraft design of `testdata/models`.
fn sc_fixture(file: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(file).display().to_string()
}

/// #3814: an import from a `.sc` file answers with the link it recorded: the
/// file and the SHA-256 of its bytes, the same record `get_job` shows.
#[test]
fn a_sc_import_answers_with_its_source_link() {
    let path = sc_fixture("filleted_block.sc");
    let mut c = Client::new();
    let out = c.ok("import_model", json!({ "path": path, "name": "part" }));
    let want = camcraft_app::model_source::read(Path::new(&path)).expect("digest");
    assert_eq!(out["source"], json!({ "path": want.path, "sha256": want.sha256 }), "{out}");
    assert!(out.get("changes").is_none(), "a first import has nothing to compare: {out}");
    let job = c.ok("get_job", json!({}));
    let model = job["models"].as_array().and_then(|m| m.iter().find(|m| m["name"] == json!("part"))).cloned();
    assert_eq!(model.map(|m| m["source"].clone()), Some(out["source"].clone()), "{job}");
}

/// #3814: a `.sc` update under the same name answers with the counts of what
/// moved and with the new link. The generated operation on the model goes
/// stale: the update does not generate it again, and posts nothing.
#[test]
fn a_sc_update_counts_changes_and_leaves_operations_stale() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": sc_fixture("filleted_block.sc"), "name": "part" }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "F1" }));
    let g = c.ok("generate", json!({}));
    assert_eq!(g["generated"][0]["status"], json!("ok"), "{g}");

    let newer = sc_fixture("hole_on_pocket_wall.sc");
    let out = c.ok("import_model", json!({ "path": newer, "name": "part" }));
    let ch = &out["changes"];
    for domain in ["faces", "patches", "chains"] {
        for key in ["carried", "added", "missing"] {
            count(ch, domain, key);
        }
    }
    assert!(ch["summary"].as_str().is_some_and(|s| !s.is_empty()), "{ch}");
    let want = camcraft_app::model_source::read(Path::new(&newer)).expect("digest");
    assert_eq!(out["source"], json!({ "path": want.path, "sha256": want.sha256 }), "the update trades the link: {out}");
    // Nothing was posted by the update: the answer carries no program.
    for key in ["program", "output", "posted"] {
        assert!(out.get(key).is_none(), "{key}: {out}");
    }
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["name"], json!("F1"), "{job}");
    assert_eq!(job["operations"][0]["status"], json!("stale"), "not generated again: {job}");
}

/// #3814: the tool list tells a chat that import_model takes SolidCraft files.
#[test]
fn import_model_description_names_solidcraft_files() {
    let mut c = Client::new();
    let list = c.request("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools");
    let import = tools.iter().find(|t| t["name"] == json!("import_model")).expect("import_model");
    let text = import["description"].as_str().expect("description");
    assert!(text.contains(".sc") && text.contains(".solidcraft"), "{text}");
}

// ---- #6539: two readouts that said more than the data holds ----------
// The machine table's underside is a collision slab of a million mm; it is
// no travel limit, so the readout says "not stated" for it and keeps the
// table's top Z (the machine file's Z travel minimum). `faces_total`
// counts mesh planes, so `list_features` says so and counts the facets.

const PICOMAX: &str = "Fehlmann Picomax 55 (iTNC 530)";

fn assert_table(t: &Value) {
    assert!(t["min"][2].is_null(), "the underside depth is not a travel limit: {t}");
    assert_eq!(t["underside"], json!("not stated"), "{t}");
    // X and Y span and the top Z are the machine file's own numbers.
    assert_eq!(t["min"][0], json!(-500.0), "{t}");
    assert_eq!(t["max"][0], json!(500.0), "{t}");
    assert_eq!(t["min"][1], json!(-255.0), "{t}");
    assert_eq!(t["max"][2], json!(-147.0), "{t}");
}

#[test]
fn the_machine_table_readout_does_not_state_a_travel_below_the_file() {
    let mut c = Client::new();
    let m = c.ok("load_machine", json!({ "builtin": PICOMAX }));
    assert_table(&m["table"]);
    let f = c.ok("get_fixture_findings", json!({}));
    assert_table(&f["workholding"][0]["table"]);
}

#[test]
fn list_features_says_that_faces_are_mesh_planes_and_counts_the_facets() {
    let mut tris = Vec::new();
    plate(&circle((0.0, 0.0), 10.0, 24), None, 0.0, 10.0, &mut tris);
    let mut s = String::from("solid cyl\n");
    for t in &tris {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid cyl\n");
    let path = tmp_dir("table-readouts").join("cyl.stl");
    std::fs::write(&path, s).expect("write stl");
    let mut c = Client::new();
    let out = c.ok("import_model", json!({ "path": path.display().to_string(), "name": "cyl" }));
    assert_eq!(out["model"], json!("cyl"), "{out}");
    let f = c.ok("list_features", json!({ "model": "cyl", "kinds": ["faces", "patches"] }));
    assert_eq!(f["facets_total"], json!(tris.len()), "{f}");
    assert!(f["faces_basis"].as_str().is_some_and(|b| b.starts_with("mesh planes")), "{f}");
    // The curved wall is one mesh plane for each facet: more than the smooth faces.
    assert!(f["faces_total"].as_u64() > f["patches_total"].as_u64(), "{f}");
}
