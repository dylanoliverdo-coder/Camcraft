//! #3573: the reamer and counterbore tool kinds in the native tool
//! library and the project file. A library that holds one says version 9;
//! a library without one keeps its older number, and an older file loads
//! unchanged. The kinds' own numbers (a reamer's lead chamfer, a
//! counterbore's pilot) are refused by name when they make no tool.
//!
//! The tools are stated as JSON: the file words are the contract.
//!
//! Gate map (#3573): covers camcraft_app::tool_library, camcraft_app::project
//! (file), camcraft_app::commands (tool_import).
//!
//! Provenance: our own tests over our own format; reamer and counterbore
//! geometry as machining handbooks describe it. No vendor material.
//!
//! A submodule of the `tool_library` suite (#3187).

use super::*;

/// A catalog tool's definition with `patch` merged over it.
fn def(base: &str, patch: Value) -> Value {
    let mut d = project::tool_to_json(&cat(base));
    if let (Value::Object(o), Value::Object(p)) = (&mut d, patch) {
        o.extend(p);
    }
    d
}

fn reamer() -> Value {
    def("DR-0600", json!({ "kind": "reamer", "tip_angle": 90.0, "tip_diameter": 5.4, "flutes": 6, "flute_len": 25.0 }))
}

fn piloted_counterbore() -> Value {
    def(
        "EM-1000-4FL",
        json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 6.6, "width": 5.0, "flute_len": 20.0 }),
    )
}

fn library(version: u64, tools: &[(&str, Value)]) -> String {
    let tools: Vec<Value> = tools.iter().map(|(n, d)| json!({ "name": n, "definition": d })).collect();
    json!({ "format": "camcraft-tools", "version": version, "units": "mm", "tools": tools }).to_string()
}

fn has_point(t: &Tool, z: f64, r: f64) -> bool {
    t.profile().iter().any(|(pz, pr)| (pz - z).abs() < 1e-9 && (pr - r).abs() < 1e-9)
}

#[test]
fn a_reamer_and_a_counterbore_save_and_reload_in_a_library_and_a_project() {
    let (w, mut h) = world_with(&[]);
    let text = library(9, &[("RM-0600", reamer()), ("CB-1100", piloted_counterbore())]);
    import(&w, &mut h, &text).expect("a version 9 library with the hole kinds is read");

    let rm = tool_named(&w, "RM-0600").expect("the reamer landed");
    assert_eq!(rm.kind.to_string(), "reamer");
    // The 45 degree lead: from the 5.4 mm front out to the 6 mm body.
    assert!(has_point(&rm, 0.0, 2.7) && has_point(&rm, 0.3, 3.0), "{:?}", rm.profile());

    let cb = tool_named(&w, "CB-1100").expect("the counterbore landed");
    assert_eq!(cb.kind.to_string(), "counterbore");
    // The pilot: 6.6 mm across for 5 mm, then the 11 mm cutting face.
    assert!(has_point(&cb, 0.0, 3.3) && has_point(&cb, 5.0, 3.3) && has_point(&cb, 5.0, 5.5), "{:?}", cb.profile());

    let out = export_tool_library(&w).expect("export");
    let doc: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["version"], json!(9), "a library with a hole kind says version 9");
    let back = parse_tool_library(&out).expect("the export reads back");
    let named = |n: &str| back.iter().find(|t| t.name == n).map(|t| t.tool.clone());
    assert_eq!(named("RM-0600"), Some(rm.clone()));
    assert_eq!(named("CB-1100"), Some(cb.clone()));

    let file = std::env::temp_dir().join(format!("camcraft-3573-{}.camproj", std::process::id()));
    project::save(&w, &file).expect("save");
    let loaded = new_world();
    project::load(&loaded, &file).expect("load");
    std::fs::remove_file(&file).ok();
    assert_eq!(tool_named(&loaded, "RM-0600"), Some(rm));
    assert_eq!(tool_named(&loaded, "CB-1100"), Some(cb));
}

#[test]
fn a_library_without_the_hole_kinds_keeps_its_older_version() {
    let tools = first_two();
    let (w, _) = world_with(&tools);
    let out = export_tool_library(&w).expect("export");
    let doc: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["version"], json!(1), "no hole kind: the older number stays");
    assert_eq!(parse_tool_library(&out).expect("an older library loads").len(), 2);
}

#[test]
fn the_hole_kinds_refuse_numbers_that_make_no_tool_by_name() {
    let cases = [
        // A front as wide as the body is no lead chamfer.
        (def("DR-0600", json!({ "kind": "reamer", "tip_angle": 90.0, "tip_diameter": 6.0 })), "front diameter"),
        // A front diameter needs the angle that reaches it.
        (def("DR-0600", json!({ "kind": "reamer", "tip_angle": 0.0, "tip_diameter": 5.4 })), "lead angle"),
        // A pilot as wide as the cutter leaves no cutting face.
        (
            def("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 11.0, "width": 5.0 })),
            "pilot diameter",
        ),
        // A pilot needs a length, and a length needs a pilot.
        (
            def("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 6.6, "width": 0.0 })),
            "pilot length",
        ),
        (
            def("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 0.0, "width": 5.0 })),
            "pilot length",
        ),
    ];
    for (d, word) in cases {
        let (w, mut h) = world_with(&[]);
        let err = import(&w, &mut h, &library(9, &[("T", d.clone())])).expect_err("refused");
        assert!(err.contains(word), "{d}: the refusal names the {word}: {err}");
        assert!(tool_names(&w).is_empty(), "nothing landed");
    }
}
