//! Refusals, undo, project-file round-trip, and MCP door tests for 2D Adaptive rest machining (#1446).

use camcraft_app::commands::EditOperationParams;
use camcraft_app::geo2d::Point2;
use camcraft_app::machining2d::{
    AdaptiveMethod, CornerRelief, CornerReliefChoice, CornerReliefKind, CornerReliefOverride, RestParams, RestSource,
    REST_ADAPTIVE_ENTERED,
};
use camcraft_app::mcp::Server;
use camcraft_app::operation::rest_op::{
    REST_ADAPTIVE_ARC_TURNS, REST_ADAPTIVE_CORNER_RELIEF, REST_ADAPTIVE_TILTED, REST_ADAPTIVE_TROCHOIDAL,
};
use camcraft_app::operation::{self, OpStatus, Tilt};
use camcraft_app::{model, project};
use pocket_support::write_stl;
use serde_json::{Value, json};

use super::*;

#[test]
fn what_the_rest_planner_does_not_read_is_refused_by_name_at_the_edit() {
    let (world, _h, _) = job(FLOOR);
    // An entered previous tool proves nothing.
    let entered = RestParams { source: RestSource::EnteredTool, previous_tool_diameter: 12.0, ..from_ops() };
    let why = edit_refused(&world, adaptive(Some(entered)));
    assert!(why.contains(REST_ADAPTIVE_ENTERED), "{why}");
    let why = edit_refused(&world, adaptive(Some(RestParams { allowance: -0.1, ..from_ops() })));
    assert!(why.contains("rest allowance"), "{why}");
    let tilted = Tilt { basis_version: 1, a_deg: 20.0, b_deg: 0.0, origin: [0.0, 0.0, TOP] };
    let dogbone = CornerRelief { kind: CornerReliefKind::Dogbone, ..Default::default() };
    let ov_only = CornerRelief {
        overrides: vec![CornerReliefOverride { at: Point2::new(15.0, 10.0), choice: CornerReliefChoice::Dogbone }],
        ..Default::default()
    };
    let on = Some(from_ops());
    let off = CornerRelief::default();
    let cases = [
        (REST_ADAPTIVE_TROCHOIDAL, adaptive_with(on, AdaptiveMethod::Trochoidal, false, off.clone(), None)),
        (REST_ADAPTIVE_ARC_TURNS, adaptive_with(on, AdaptiveMethod::Spiral, true, off.clone(), None)),
        (REST_ADAPTIVE_CORNER_RELIEF, adaptive_with(on, AdaptiveMethod::Spiral, false, dogbone.clone(), None)),
        (REST_ADAPTIVE_CORNER_RELIEF, adaptive_with(on, AdaptiveMethod::Spiral, false, ov_only, None)),
        (REST_ADAPTIVE_TILTED, adaptive_with(on, AdaptiveMethod::Spiral, false, off, Some(tilted))),
    ];
    for (name, p) in cases {
        let why = edit_refused(&world, p);
        assert!(why.contains(name), "expected '{name}', got: {why}");
    }
    // The same options without rest machining stay legal or keep their own refusal.
    assert!(EditOperationParams::new(&world, "A2", adaptive(None)).is_ok());
    assert!(EditOperationParams::new(&world, "A2", adaptive_with(None, AdaptiveMethod::Spiral, false, dogbone, None)).is_ok());
}

#[test]
fn a_document_past_the_door_is_refused_at_generation() {
    let (world, mut h, _) = job(FLOOR);
    generate(&world, &mut h, "R1");
    let e = model::find_by_name(&world, "A2").expect("op");
    let entered = RestParams { source: RestSource::EnteredTool, previous_tool_diameter: 12.0, ..from_ops() };
    let dogbone = CornerRelief { kind: CornerReliefKind::Dogbone, ..Default::default() };
    let off = CornerRelief::default();
    for (name, rest, method, relief) in [
        (REST_ADAPTIVE_ENTERED, entered, AdaptiveMethod::Spiral, off.clone()),
        (REST_ADAPTIVE_TROCHOIDAL, from_ops(), AdaptiveMethod::Trochoidal, off),
        (REST_ADAPTIVE_CORNER_RELIEF, from_ops(), AdaptiveMethod::Spiral, dogbone),
    ] {
        let mut op = model::operation_of(&world, &e).expect("operation");
        op.params = adaptive_with(Some(rest), method, false, relief, None);
        e.entity_view(&world).set(op);
        let why = refused(&world, "A2");
        assert!(why.contains(name), "expected '{name}', got: {why}");
    }
}

#[test]
fn the_group_is_an_undoable_edit_a_project_file_key_and_moves_the_stamp() {
    let (world, mut h, _) = job(FLOOR);
    generate(&world, &mut h, "R1");
    generate(&world, &mut h, "A2");
    let e = model::find_by_name(&world, "A2").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    assert_eq!(rest_of(&world, "A2"), Some(from_ops()));
    // Off is an edit: the path on record is stale, undo brings it back.
    h.execute(&world, EditOperationParams::new(&world, "A2", adaptive(None)).expect("edit"));
    assert_eq!(rest_of(&world, "A2"), None);
    assert_eq!(operation::status_of(&world, &e), OpStatus::Stale, "the rest group moves the stamp");
    h.undo(&world);
    assert_eq!(rest_of(&world, "A2"), Some(from_ops()));
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    h.redo(&world);
    assert_eq!(rest_of(&world, "A2"), None);
    h.undo(&world);
    // The allowance moves the stamp too.
    let wide = RestParams { allowance: 0.3, ..from_ops() };
    h.execute(&world, EditOperationParams::new(&world, "A2", adaptive(Some(wide))).expect("edit"));
    assert_eq!(operation::status_of(&world, &e), OpStatus::Stale, "the allowance moves the stamp");
    // The file states the group; without it the file has no key, as before.
    let on = project::params_to_json(&adaptive(Some(wide)));
    let rest = on.as_object().and_then(|o| o.values().next()).and_then(|v| v.get("rest")).cloned();
    assert_eq!(
        rest,
        Some(json!({ "source": "previous_operations", "previous_tool_diameter": 0.0, "previous_corner_radius": 0.0, "previous_stock_to_leave": 0.0, "allowance": 0.3 })),
        "{on}"
    );
    assert_eq!(project::params_from_json(&on).expect("round trip"), adaptive(Some(wide)));
    let off = project::params_to_json(&adaptive(None));
    assert!(!off.to_string().contains("rest"), "{off}");
    assert_eq!(project::params_from_json(&off).expect("round trip"), adaptive(None));
}

pub(super) fn call(s: &mut Server, id: i64, name: &str, args: Value) -> (bool, Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = s.handle(&msg).expect("a reply");
    let r = &reply["result"];
    let err = r["isError"] == json!(true);
    (err, if err { r["content"][0]["text"].clone() } else { r["structuredContent"].clone() })
}

#[test]
fn mcp_sets_the_group_refuses_the_entered_tool_undoes_and_the_project_keeps_it() {
    let dir = std::env::temp_dir();
    let stl = dir.join(format!("camcraft-1446-{}.stl", std::process::id()));
    write_stl(&part(), &stl);
    let mut s = Server::new();
    for (i, (name, args)) in [
        ("import_model", json!({ "path": stl.to_string_lossy(), "name": "part" })),
        ("add_tool", json!({ "catalog": SMALL })),
        ("add_operation", json!({ "kind": "2D Adaptive", "tool": SMALL, "source": "part", "name": "A" })),
    ]
    .into_iter()
    .enumerate()
    {
        let (err, body) = call(&mut s, i as i64 + 1, name, args);
        assert!(!err, "{name}: {body}");
    }
    let _ = std::fs::remove_file(&stl);
    // An entered previous tool is refused by name, and nothing changes.
    let (err, body) = call(&mut s, 10, "edit_operation", json!({ "name": "A", "params": { "rest": { "previous_tool_diameter": 12 } } }));
    assert!(err && body.to_string().contains(REST_ADAPTIVE_ENTERED), "{body}");
    // #5642: the same refusal when the entered tool is stated by its listed word.
    let (err, body) = call(&mut s, 15, "edit_operation", json!({ "name": "A", "params": { "rest": { "source": "entered_tool", "previous_tool_diameter": 12 } } }));
    assert!(err && body.to_string().contains(REST_ADAPTIVE_ENTERED), "{body}");
    let (err, body) = call(&mut s, 11, "edit_operation", json!({ "name": "A", "params": { "rest": { "source": "previous_operations", "allowance": 0.2 } } }));
    assert!(!err, "{body}");
    assert!(body["params"].to_string().contains("previous_operations"), "{body}");
    let file = dir.join(format!("camcraft-1446-{}.camproj", std::process::id()));
    let path = file.to_string_lossy().into_owned();
    let (err, body) = call(&mut s, 12, "save_project", json!({ "path": path }));
    assert!(!err, "{body}");
    let mut loaded = Server::new();
    let (err, body) = call(&mut loaded, 1, "open_project", json!({ "path": path }));
    let _ = std::fs::remove_file(&file);
    assert!(!err, "{body}");
    let (_, job) = call(&mut loaded, 2, "get_job", json!({}));
    assert!(job.to_string().contains("previous_operations"), "the reopened project keeps the group: {job}");
    let (err, body) = call(&mut s, 13, "undo", json!({}));
    assert!(!err, "{body}");
    let (_, job) = call(&mut s, 14, "get_job", json!({}));
    assert!(!job.to_string().contains("previous_operations"), "undo removes the group: {job}");
}
