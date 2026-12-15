//! #3850: the script verbs as the window's MCP tools. Refusals are
//! checked by the reason they name, not by their whole text.
//! Provenance: our own tests over our own mapping; no HSMWorks material.

use super::translate;
use serde_json::{json, Value};

fn one(name: &str, args: &[Value]) -> (String, Value) {
    let mut calls = translate(name, args).expect("the verb has a window form");
    assert_eq!(calls.len(), 1, "{name}: one tool call");
    calls.remove(0)
}

fn refusal(name: &str, args: &[Value]) -> String {
    translate(name, args).expect_err("refused on a window")
}

#[test]
fn verbs_map_onto_their_window_tools() {
    assert_eq!(one("call", &[json!("add_tool"), json!({"catalog": "X"})]), ("add_tool".into(), json!({"catalog": "X"})));
    assert_eq!(one("call", &[json!("get_job")]), ("get_job".into(), json!({})));
    assert_eq!(one("save", &[]), ("save_project".into(), json!({})));
    assert_eq!(
        one("save", &[json!("a.camproj"), json!({"overwrite": true})]),
        ("save_project".into(), json!({"path": "a.camproj", "overwrite": true}))
    );
    assert_eq!(
        one("import", &[json!("p.stl"), Value::Null, json!(5000)]),
        ("import_model".into(), json!({"path": "p.stl", "facet_budget": 5000}))
    );
    assert_eq!(
        one("importDxf", &[json!("p.dxf"), json!({"units": "mm"})]),
        ("import_dxf".into(), json!({"path": "p.dxf", "units": "mm"}))
    );
    assert_eq!(one("insertText", &[json!("AB"), json!({"height": 5})]), ("insert_text".into(), json!({"text": "AB", "height": 5})));
    assert_eq!(
        one("importTools", &[json!("t.camtools"), json!("update")]),
        ("import_tool_library".into(), json!({"path": "t.camtools", "mode": "update"}))
    );
    assert_eq!(one("verify", &[]), ("verify".into(), json!({})));
    assert_eq!(one("check", &[json!("Face1")]), ("verify".into(), json!({"name": "Face1"})));
    assert_eq!(
        one("post", &[json!({"to": "o.nc", "cps": "fanuc"})]),
        ("post".into(), json!({"output": "o.nc", "post": "fanuc"}))
    );
    let runs = translate("generate", &[json!("A"), json!("B")]).expect("generate");
    assert_eq!(runs, vec![("generate".into(), json!({"name": "A"})), ("generate".into(), json!({"name": "B"}))]);
    assert_eq!(one("generate", &[]), ("generate".into(), json!({})));
}

#[test]
fn verbs_without_a_window_form_are_refused_by_name() {
    assert!(refusal("load", &[json!("a.camproj")]).contains("File > Open"));
    assert!(refusal("operations", &[]).contains("get_job"));
    assert!(refusal("report", &[]).contains("get_job"));
    assert!(refusal("post", &[json!({"to": "o.nc", "program": true})]).contains("\"program\""));
    assert!(refusal("post", &[json!({"to": "o.nc", "options": {}})]).contains("\"options\""));
    assert!(refusal("post", &[json!({})]).contains("\"to\""));
    assert!(refusal("verify", &[json!("A"), json!("B")]).contains("at most one"));
    assert!(refusal("call", &[json!("get_job"), json!([1])]).contains("must be an object"));
    assert!(refusal("save", &[json!("a"), json!({"nope": 1})]).contains("nope"));
    assert!(refusal("import", &[json!("a"), json!("b"), json!(1), json!("mm"), json!(2)]).contains("at most 4"));
}
