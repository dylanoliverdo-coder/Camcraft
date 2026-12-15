//! #3902: a flat-bottom drill (180-degree point) is accepted by tool sanity,
//! imports cleanly from `.camtools`, and round-trips bit-exact through both
//! `.camtools` export/import and `.camproj` save/load without bumping the
//! library format version. Other tool kinds still refuse `tip_angle >= 180`
//! and drills still refuse `tip_angle > 180` or `<= 60`.
//!
//! Gate map (#3902): covers camcraft_tools (tool_sanity, meridian, tools),
//! camcraft_app::tool_library, camcraft_app::project (file).
//!
//! Provenance: our own tests over our own format; flat-bottom drill geometry
//! from general machining practice. No vendor material.
//!
//! A submodule of the `tool_library` suite (#3187).

use super::*;

fn def(base: &str, patch: Value) -> Value {
    let mut d = project::tool_to_json(&cat(base));
    if let (Value::Object(o), Value::Object(p)) = (&mut d, patch) {
        o.extend(p);
    }
    d
}

fn library(version: u64, tools: &[(&str, Value)]) -> String {
    let tools: Vec<Value> = tools.iter().map(|(n, d)| json!({ "name": n, "definition": d })).collect();
    json!({ "format": "camcraft-tools", "version": version, "units": "mm", "tools": tools }).to_string()
}

#[test]
fn flat_bottom_drill_180_roundtrips_through_camtools_and_project() {
    let (w, mut h) = world_with(&[]);
    let fb = def("DR-0600", json!({ "kind": "drill", "diameter": 8.0, "tip_angle": 180.0, "flute_len": 30.0 }));
    import(&w, &mut h, &library(1, &[("FB-0800", fb)])).expect("180-degree flat-bottom drill imports");

    let t = tool_named(&w, "FB-0800").expect("flat-bottom drill landed");
    assert_eq!((t.diameter, t.tip_angle), (8.0, 180.0));
    let prof = t.profile();
    assert_eq!(prof[0], (0.0, 0.0));
    assert_eq!(prof[1], (0.0, 4.0), "flat bottom disc: {prof:?}");
    assert_eq!(prof[2], (30.0, 4.0));

    let out = export_tool_library(&w).expect("export");
    let back = parse_tool_library(&out).expect("re-import");
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].tool, t);

    let file = std::env::temp_dir().join(format!("camcraft-3902-{}.camproj", std::process::id()));
    project::save(&w, &file).expect("save");
    let loaded = new_world();
    project::load(&loaded, &file).expect("load");
    std::fs::remove_file(&file).ok();
    assert_eq!(tool_named(&loaded, "FB-0800"), Some(t));
}

#[test]
fn flat_bottom_drill_bounds_and_other_kinds_stay_refused() {
    let cases = [
        (def("DR-0600", json!({ "kind": "drill", "tip_angle": 180.5 })), "at most 180"),
        (def("DR-0600", json!({ "kind": "drill", "tip_angle": 60.0 })), "over 60"),
        (def("CM-0600-90", json!({ "kind": "taper", "tip_angle": 180.0 })), "under 180"),
        (def("EM-1000-4FL", json!({ "kind": "end_mill", "tip_angle": 180.0 })), "under 180"),
    ];
    for (d, word) in cases {
        let (w, mut h) = world_with(&[]);
        let err = import(&w, &mut h, &library(1, &[("T", d.clone())])).expect_err("refused");
        assert!(err.contains(word), "{d}: expected {word:?} in {err}");
        assert!(tool_names(&w).is_empty(), "nothing landed");
    }
}
