//! Pins for #4779: a project file with a corrupt row is refused on open,
//! by name, before any world write. A zero-norm rotation on a model,
//! fixture or stock row is refused (the WCS row had this rule since
//! #327). Two rows with one name are refused: the by-name lookups keep
//! only one of them, so the post could read the wrong row.
//! Provenance: our own fixtures over the shipped workholding guide file.
//!
//! Gate map: covers app::project (apply, row_checks, validate).

use camcraft_app::model;
use camcraft_app::project;
use camcraft_app::world::new_world;

use serde_json::{Value, json};

const GUIDE: &str = include_str!("../../../../examples/guide-workholding.camproj");

fn doc() -> Value {
    serde_json::from_str(GUIDE).expect("the guide file is JSON")
}

fn rows(doc: &mut Value) -> &mut Vec<Value> {
    doc["entities"].as_array_mut().expect("entities")
}

fn open_err(doc: &Value) -> String {
    let world = new_world();
    let err = project::open(&world, &doc.to_string()).expect_err("a corrupt row must not load");
    // Refused before any world write: no row of the file is in the world.
    for name in ["Workpiece", "Stock", "Setup1", "Parallels"] {
        assert!(model::find_by_name(&world, name).is_none(), "'{name}' was written: {err}");
    }
    err.to_string()
}

#[test]
fn the_unedited_guide_file_opens() {
    project::open(&new_world(), GUIDE).expect("the shipped file loads");
}

#[test]
fn a_zero_norm_rotation_on_a_model_fixture_or_stock_row_is_refused_by_name() {
    for name in ["Workpiece", "Parallels", "Stock"] {
        let mut d = doc();
        let row = rows(&mut d).iter_mut().find(|e| e["name"] == name).expect("row");
        row["rotation"] = json!([0.0, 0.0, 0.0, 0.0]);
        let err = open_err(&d);
        assert!(
            err.contains(&format!("'{name}' has a non-finite or degenerate placement")),
            "{name}: {err}"
        );
    }
}

#[test]
fn two_rows_with_one_name_are_refused_by_name() {
    let mut d = doc();
    let setup = rows(&mut d).iter().find(|e| e["name"] == "Setup1").expect("Setup1").clone();
    rows(&mut d).push(setup);
    let err = open_err(&d);
    assert!(err.contains("two entities are named 'Setup1'"), "{err}");

    // Two kinds with one name are refused too: a tool named as a model.
    let mut d = doc();
    let tool = rows(&mut d).iter_mut().find(|e| e["kind"] == "tool").expect("a tool row");
    tool["name"] = json!("Workpiece");
    let err = open_err(&d);
    assert!(err.contains("two entities are named 'Workpiece'"), "{err}");
}
