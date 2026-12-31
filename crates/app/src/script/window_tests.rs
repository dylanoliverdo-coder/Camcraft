//! #3850: the script verbs as the window's MCP tools. Refusals are
//! checked by the reason they name, not by their whole text. #8281 r6:
//! a verb that moved an anchored origin on the window names it in the
//! run's log, once per verb.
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

/// #8281 r6 (the pre-review's W1): `--ui script` against a stand-in
/// window. The script runs on its own thread; this thread answers each
/// verb through `answer_live` on its own World, as the window's MCP host
/// does. Each moving verb names G54 once in the run's log and carries the
/// key in its answer; a verb that moves nothing adds no line.
#[test]
fn a_window_verb_that_moved_an_origin_names_it_in_the_log() {
    use std::time::{Duration, Instant};

    use crate::commands::History;
    use crate::mcp::link_client::{Select, Session};
    use crate::mcp::{answer_live, Inbox};

    let dir = tempfile::tempdir().expect("a scratch dir");
    let inbox = Inbox::link(dir.path(), Box::new(|| {})).expect("link");
    let world = crate::world::new_world();
    let mut history = History::default();
    let at = dir.path().to_path_buf();
    let client = std::thread::spawn(move || {
        let session = Session::open(&at, &Select::Only).expect("session");
        let src = r#"
cam.call("set_stock", { box: { dx: 80, dy: 60, dz: 20 } });
cam.call("set_wcs", { stock_point: { x: "min", y: "min", z: "max" } });
var s = cam.call("set_stock", { box: { dx: 90, dy: 70, dz: 30 } });
var g = cam.call("get_job");
var u = cam.call("undo");
({ s: s, g: g, u: u })
"#;
        super::run_on_window(src, session)
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    while !client.is_finished() {
        assert!(Instant::now() < deadline, "the script did not finish");
        while let Some(req) = inbox.next() {
            let a = answer_live(&world, &mut history, None, req.line());
            req.answer(a.reply);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = client.join().expect("the script thread");
    assert!(out.ok, "{:?}", out.errors);
    assert_eq!(out.result["s"]["origins_moved"], json!(["G54"]), "{}", out.result);
    assert_eq!(out.result["u"]["origins_moved"], json!(["G54"]), "{}", out.result);
    assert!(out.result["g"].get("origins_moved").is_none(), "{}", out.result);
    let line = "moved with the stock in the window (the window names from and to)";
    assert_eq!(
        out.logs,
        vec![format!("cam.call: G54 {line}"), format!("cam.call: G54 {line}")],
        "one line per moving verb"
    );
}
