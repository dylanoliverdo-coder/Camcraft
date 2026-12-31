//! #744 MCP integration tests for DXF/profile fixtures and STEP preservation.
//! Gate map (M4.4): covers app::mcp::fixture_profile_tools,
//! app::commands::profile_fixture, app::commands::import_model.
//! Provenance: clean-room test over our own MCP dispatcher and schema validator.

use std::path::Path;

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

fn call(srv: &mut Server, tool: &str, args: Value) -> Result<Value, String> {
    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": tool, "arguments": args }
    });
    let v = srv.handle(&req).expect("mcp response");
    if let Some(err) = v.get("error") {
        return Err(err.to_string());
    }
    let res = &v["result"];
    let text = res["content"][0]["text"].as_str().unwrap_or("");
    if res.get("isError").and_then(Value::as_bool) == Some(true) {
        Err(text.to_owned())
    } else {
        Ok(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned())))
    }
}

fn spun_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
     0\nSECTION\n2\nENTITIES\n\
     0\nLINE\n8\nCENTRELINE\n10\n0\n20\n0\n11\n30\n21\n0\n\
     0\nLINE\n8\nPROFILE\n10\n0\n20\n0\n11\n0\n21\n25\n\
     0\nLINE\n8\nPROFILE\n10\n0\n20\n25\n11\n20\n21\n25\n\
     0\nLINE\n8\nPROFILE\n10\n20\n20\n25\n11\n20\n21\n0\n\
     0\nENDSEC\n0\nEOF\n"
}

#[test]
fn mcp_fixture_profile_workflow_imports_edits_exports_and_keeps_step() {
    let mut srv = Server::new();

    // Import spun DXF fixture, edit it, export DXF back.
    let imp = call(
        &mut srv,
        "import_dxf_fixture",
        json!({ "kind": "spun", "name": "Jaw", "dxf": spun_dxf() }),
    )
    .expect("import spun DXF");
    assert_eq!(imp["fixture"], "Jaw");
    assert_eq!(imp["has_step_source"], false);
    assert_eq!(imp["profile"]["kind"], "spun");

    let edited = call(
        &mut srv,
        "set_fixture_profile",
        json!({
            "name": "Jaw",
            "profile": {
                "kind": "spun",
                "points": [
                    { "z": 0.0, "r": 0.0 },
                    { "z": 0.0, "r": 18.0 },
                    { "z": 20.0, "r": 18.0 },
                    { "z": 20.0, "r": 0.0 }
                ]
            }
        }),
    )
    .expect("edit profile");
    assert_eq!(edited["profile"]["points"][1]["r"], 18.0);

    let dxf = call(&mut srv, "export_fixture_dxf", json!({ "name": "Jaw" })).expect("export dxf");
    assert!(dxf["dxf"].as_str().unwrap_or("").contains("CENTRELINE"));

    // Import STEP model -> tag as fixture -> derive profile -> STEP source stays & set_fixture_profile is refused.
    let step_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/box.step");
    call(&mut srv, "import_model", json!({ "path": step_path, "name": "Block" })).expect("import STEP");
    call(&mut srv, "add_fixture", json!({ "model": "Block" })).expect("tag fixture");

    let before = call(&mut srv, "get_fixture_profile", json!({ "name": "Block" })).expect("get before");
    assert_eq!(before["has_step_source"], true);
    assert!(before["profile"].is_null());

    let derived = call(
        &mut srv,
        "derive_fixture_profile",
        json!({ "name": "Block", "kind": "extruded", "axis": "z" }),
    )
    .expect("derive");
    assert_eq!(derived["has_step_source"], true);
    assert_eq!(derived["profile"]["kind"], "extruded");

    let err = call(
        &mut srv,
        "set_fixture_profile",
        json!({
            "name": "Block",
            "profile": {
                "kind": "spun",
                "points": [{ "z": 0.0, "r": 0.0 }, { "z": 0.0, "r": 10.0 }, { "z": 10.0, "r": 0.0 }]
            }
        }),
    )
    .expect_err("must refuse overwriting STEP fixture");
    assert!(err.contains("STEP"), "{err}");
}

/// PR #2101 review P1: `derive_fixture_profile` must not replace the
/// generating profile of a DXF/profile fixture. That replaced its curved
/// chord bound with a bulge-free polygon and cleared a real collision.
#[test]
fn mcp_derive_fixture_profile_refuses_generated_fixture_and_keeps_its_profile() {
    let mut srv = Server::new();
    let imp = call(
        &mut srv,
        "import_dxf_fixture",
        json!({ "kind": "spun", "name": "Jaw", "dxf": spun_dxf() }),
    )
    .expect("import spun DXF");
    let profile = imp["profile"].clone();
    assert_eq!(profile["kind"], "spun");

    for args in [
        json!({ "name": "Jaw", "kind": "spun" }),
        json!({ "name": "Jaw", "kind": "extruded", "axis": "z" }),
        json!({ "name": "Jaw", "kind": "extruded", "axis": "x" }),
    ] {
        let err = call(&mut srv, "derive_fixture_profile", args).expect_err("derive is refused");
        assert!(err.contains("'Jaw'") && err.contains("generated from its own profile"), "{err}");
        let now = call(&mut srv, "get_fixture_profile", json!({ "name": "Jaw" })).expect("get");
        assert_eq!(now["profile"], profile, "a refused derive leaves the profile");
    }

    // The import is the only history step: a refusal adds none.
    call(&mut srv, "undo", json!({})).expect("undo the import");
    call(&mut srv, "get_fixture_profile", json!({ "name": "Jaw" })).expect_err("fixture gone");
    call(&mut srv, "undo", json!({})).expect_err("nothing else to undo");
    call(&mut srv, "redo", json!({})).expect("redo the import");
    let back = call(&mut srv, "get_fixture_profile", json!({ "name": "Jaw" })).expect("get");
    assert_eq!(back["profile"], profile);
    call(&mut srv, "derive_fixture_profile", json!({ "name": "Jaw", "kind": "spun" }))
        .expect_err("still refused after redo");
}

/// #4711: a fixture DXF that states no units is refused by name; "units" states them.
#[test]
fn mcp_import_dxf_fixture_refuses_a_unitless_file_until_units_is_stated() {
    let mut srv = Server::new();
    let unitless = spun_dxf().replace("9\n$INSUNITS\n70\n4\n", "9\n$INSUNITS\n70\n0\n");
    assert_ne!(unitless, spun_dxf(), "the fixture header was rewritten");
    let rect = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nPROFILE\n90\n4\n70\n1\n\
                10\n0\n20\n0\n10\n2\n20\n0\n10\n2\n20\n1\n10\n0\n20\n1\n0\nENDSEC\n0\nEOF\n";

    for args in [
        json!({ "kind": "spun", "name": "Jaw", "dxf": unitless }),
        json!({ "kind": "extruded", "name": "Block", "dxf": rect, "depth": 10.0 }),
    ] {
        let err = call(&mut srv, "import_dxf_fixture", args).expect_err("unitless DXF is refused");
        assert!(err.contains("$INSUNITS") && err.contains("states no units"), "{err}");
    }
    call(&mut srv, "undo", json!({})).expect_err("a refusal adds no history step");
    let bad_unit = json!({ "kind": "spun", "name": "Jaw", "dxf": unitless, "units": "furlong" });
    let err = call(&mut srv, "import_dxf_fixture", bad_unit).expect_err("an unknown unit");
    assert!(err.contains("units"), "{err}");

    let max_r = |v: &Value| {
        let points = v["profile"]["points"].as_array().expect("points");
        points.iter().filter_map(|p| p["r"].as_f64()).fold(f64::MIN, f64::max)
    };
    let stated = json!({ "kind": "spun", "name": "Jaw", "dxf": unitless, "units": "inch" });
    let inch = call(&mut srv, "import_dxf_fixture", stated).expect("stated inches import");
    assert!((max_r(&inch) - 25.0 * 25.4).abs() < 1e-6, "{inch}");
    // A unit that the file states and the argument contradicts is refused (#6559).
    let mm_file = json!({ "kind": "spun", "name": "Jaw mm", "dxf": spun_dxf(), "units": "inch" });
    let err = call(&mut srv, "import_dxf_fixture", mm_file).expect_err("mm file, inch call");
    assert!(err.contains("unit conflict"), "{err}");
    let mm_same = json!({ "kind": "spun", "name": "Jaw mm", "dxf": spun_dxf(), "units": "mm" });
    let mm = call(&mut srv, "import_dxf_fixture", mm_same).expect("mm file import");
    assert!((max_r(&mm) - 25.0).abs() < 1e-6, "{mm}");
    let block_args =
        json!({ "kind": "extruded", "name": "Block", "dxf": rect, "depth": 10.0, "units": "mm" });
    let block = call(&mut srv, "import_dxf_fixture", block_args).expect("stated mm extruded");
    assert_eq!(block["profile"]["kind"], "extruded");
}

/// #6559: a fixture DXF whose stated unit differs from the "units" argument is refused by name
/// with both units and adds no history step; a match is the same fixture as no argument.
#[test]
fn mcp_import_dxf_fixture_refuses_a_file_unit_that_the_call_contradicts() {
    let mut srv = Server::new();
    let metres = spun_dxf().replace("9\n$INSUNITS\n70\n4\n", "9\n$INSUNITS\n70\n6\n");
    assert_ne!(metres, spun_dxf(), "the fixture header was rewritten");
    let rect = |code: &str| {
        format!(
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n{code}\n0\nENDSEC\n\
             0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nPROFILE\n90\n4\n70\n1\n\
             10\n0\n20\n0\n10\n2\n20\n0\n10\n2\n20\n1\n10\n0\n20\n1\n0\nENDSEC\n0\nEOF\n"
        )
    };
    for args in [
        json!({ "kind": "spun", "name": "Jaw", "dxf": metres, "units": "mm" }),
        json!({ "kind": "extruded", "name": "Block", "dxf": rect("6"), "depth": 10.0, "units": "mm" }),
    ] {
        let err = call(&mut srv, "import_dxf_fixture", args).expect_err("conflicting unit is refused");
        for part in ["unit conflict", "Meters", "Millimeters"] {
            assert!(err.contains(part), "{part} missing from {err}");
        }
    }
    call(&mut srv, "undo", json!({})).expect_err("a refusal adds no history step");
    for args in [
        json!({ "kind": "spun", "name": "Jaw plain", "dxf": spun_dxf() }),
        json!({ "kind": "spun", "name": "Jaw mm", "dxf": spun_dxf(), "units": "mm" }),
        json!({ "kind": "extruded", "name": "Block plain", "dxf": rect("4"), "depth": 10.0 }),
        json!({ "kind": "extruded", "name": "Block mm", "dxf": rect("4"), "depth": 10.0, "units": "mm" }),
    ] {
        call(&mut srv, "import_dxf_fixture", args).expect("matching or absent unit imports");
    }
    let mut profile = |name: &str| call(&mut srv, "get_fixture_profile", json!({ "name": name })).expect("get")["profile"].clone();
    assert_eq!(profile("Jaw plain"), profile("Jaw mm"));
    assert_eq!(profile("Block plain"), profile("Block mm"));
}
