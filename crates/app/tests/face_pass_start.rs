//! #3356: "Pass starts at" on Face. Face cuts serpentine rows from one
//! edge of the face to the other, so it has no inside or outside pass
//! order. MCP refuses `pass_start` on a Face by that reason, never with
//! a bare "unknown field", and the Face output does not change.
//!
//! Provenance: our own synthetic fixture (a 40 x 40 x 10 box stock) and
//! the #3316 pass-order design (`docs/decisions/3316-pass-start-shared.md`);
//! no vendor material.
//!
//! Gate map (#3356, #3564): covers app::mcp (edit's pass_start refusal) and app::project (Face load drops unknown pass_start key).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock};
use camcraft_app::machining2d::FaceHoles;
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use serde_json::{Value, json};

fn call(s: &mut Server, id: i64, name: &str, args: Value) -> Value {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    s.handle(&msg).expect("a response")["result"].clone()
}

/// Each word (Auto included) is refused on a Face, and the refusal names
/// why: the rows run edge to edge. The operation stays as it was.
#[test]
fn mcp_refuses_pass_start_on_face_by_the_row_order() {
    let mut s = Server::new();
    let ok = |r: &Value| r["isError"] != json!(true);
    assert!(ok(&call(&mut s, 1, "add_tool", json!({ "catalog": "EM-0600-4FL" }))));
    assert!(ok(&call(&mut s, 2, "set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 10.0 } }))));
    let add = call(&mut s, 3, "add_operation", json!({ "kind": "Face", "tool": "EM-0600-4FL", "name": "F1" }));
    assert!(ok(&add), "{add}");
    let before = call(&mut s, 4, "get_job", json!({})).to_string();
    for (i, word) in ["outside", "inside", "auto"].into_iter().enumerate() {
        let r = call(&mut s, 5 + i as i64, "edit_operation", json!({ "name": "F1", "params": { "pass_start": word } }));
        assert_eq!(r["isError"], json!(true), "{word} is refused on a Face: {r}");
        let text = r.to_string();
        assert!(text.contains("Face has no pass order"), "the refusal names the reason for {word}: {text}");
        assert!(text.contains("edge to edge"), "the refusal says how Face rows run: {text}");
    }
    let after = call(&mut s, 9, "get_job", json!({})).to_string();
    assert_eq!(before, after, "a refused patch changes nothing");
}

/// #3564: a `.camproj` with a hand-written `pass_start` key on a `Face`
/// operation loads with no note, drops the unknown key, and never writes
/// `pass_start` when saved again.
#[test]
fn face_project_load_drops_unknown_pass_start_without_note_and_does_not_write_it() {
    let world = new_world();
    let mut history = History::default();
    let em = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog entry");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", em).expect("tool"));
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Location::default()).expect("stock"),
    );
    let face = OpParams::Face {
        floor_stock: 0.0,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(4.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::Lift,
        tilt: None,
        picks: Default::default(),
    };
    history.execute(&world, CreateOperation::new(&world, "F1", "EM-0600-4FL", SrcRef::Stock, face.clone()).expect("op"));

    let in_path = std::env::temp_dir().join(format!("camcraft_face_pass_start_in_{}.camproj", std::process::id()));
    let out_path = std::env::temp_dir().join(format!("camcraft_face_pass_start_out_{}.camproj", std::process::id()));
    project::save(&world, &in_path).expect("save baseline");

    let raw = std::fs::read_to_string(&in_path).expect("read saved");
    assert!(!raw.contains("pass_start"), "Face does not write pass_start: {raw}");
    let mut doc: Value = serde_json::from_str(&raw).expect("parse json");
    let face_obj = doc["entities"]
        .as_array_mut()
        .expect("entities")
        .iter_mut()
        .find(|e| e["name"] == "F1")
        .and_then(|e| e["operation"]["params"]["face"].as_object_mut())
        .expect("F1 face params");
    face_obj.insert("pass_start".into(), json!("outside"));
    std::fs::write(&in_path, serde_json::to_string_pretty(&doc).expect("serialize")).expect("write modified");

    let world2 = new_world();
    let notes = project::load_noted(&world2, &in_path).expect("load with unknown pass_start");
    assert!(notes.is_empty(), "Face load emits no note for unknown pass_start: {notes:?}");
    let loaded = model::find_by_name(&world2, "F1")
        .and_then(|e| model::operation_of(&world2, &e))
        .expect("loaded F1");
    assert_eq!(loaded.params, face, "Face keeps its parameters");

    project::save(&world2, &out_path).expect("resave");
    let resaved = std::fs::read_to_string(&out_path).expect("read resaved");
    assert!(!resaved.contains("pass_start"), "resaved Face does not write pass_start: {resaved}");

    let _ = std::fs::remove_file(&in_path);
    let _ = std::fs::remove_file(&out_path);
}
