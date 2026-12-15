//! #6122: MCP shared geometries run the #5985 commands, refuse with the
//! commands' own words, and are undoable.
//! Provenance: our own MCP integration tests over this repository's command
//! layer.

use super::super::{Client, tmp_dir, write_box_stl};
use camcraft_app::commands::CommandError;
use serde_json::{Value, json};

/// A client with the box part "Left" and two of its face ids.
fn with_part(tag: &str) -> (Client, String, String) {
    let dir = tmp_dir(tag);
    let stl = dir.join("part.stl");
    write_box_stl(&stl);
    let mut client = Client::new();
    client.ok(
        "import_model",
        json!({ "path": stl.display().to_string(), "name": "Left" }),
    );
    let features = client.ok("list_features", json!({ "model": "Left", "kinds": ["faces"] }));
    let ids: Vec<String> = features["faces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|face| face["id"].as_str().map(str::to_owned))
        .collect();
    assert!(ids.len() >= 2, "a box has faces: {features}");
    (client, ids[0].clone(), ids[1].clone())
}

fn pick(id: &str) -> Value {
    json!({ "model": "Left", "id": id })
}

fn list(client: &mut Client) -> Value {
    client.ok("list_shared_geometries", json!({}))["geometries"].clone()
}

#[test]
fn mcp_shared_geometry_create_list_rename_delete_undo() {
    let (mut client, a, b) = with_part("shared-geometry-cycle");
    let created = client.ok(
        "create_shared_geometry",
        json!({ "label": " Pocket A ", "picks": [pick(&a), pick(&a), pick(&b)] }),
    );
    assert_eq!(created["key"], json!("Geometry1"));
    assert_eq!(created["name"], json!("Pocket A"));
    let picks = created["picks"].as_array().expect("picks");
    assert_eq!(picks.len(), 2, "the exact repeat is dropped: {created}");
    assert_eq!(picks[0]["id"], json!(a));
    assert_eq!(picks[1]["id"], json!(b));
    assert_eq!(list(&mut client), json!([created.clone()]));

    let renamed = client.ok(
        "rename_shared_geometry",
        json!({ "name": "Pocket A", "label": "Floor faces" }),
    );
    assert_eq!(renamed["key"], json!("Geometry1"));
    assert_eq!(list(&mut client)[0]["name"], json!("Floor faces"));
    client.ok("undo", json!({}));
    assert_eq!(list(&mut client)[0]["name"], json!("Pocket A"));

    let deleted = client.ok("delete_shared_geometry", json!({ "name": "Geometry1" }));
    assert_eq!(deleted["deleted"], json!("Geometry1"));
    assert_eq!(list(&mut client), json!([]));
    client.ok("undo", json!({}));
    assert_eq!(list(&mut client), json!([created.clone()]), "undo restores the picks");

    client.ok("undo", json!({}));
    assert_eq!(list(&mut client), json!([]), "undo takes the create back");
    client.ok("redo", json!({}));
    assert_eq!(list(&mut client), json!([created]));
}

#[test]
fn mcp_shared_geometry_refusals_are_the_commands() {
    let (mut client, a, _) = with_part("shared-geometry-refusals");
    // The server names the tool, then gives the command's own words.
    let said = |tool: &str, error: CommandError| format!("{tool}: {error}");
    let invalid = |tool: &str, text: &str| said(tool, CommandError::Invalid(text.to_owned()));

    let empty = client.refused("create_shared_geometry", json!({ "picks": [] }));
    assert_eq!(empty, invalid("create_shared_geometry", "a geometry needs at least one picked feature"));
    let taken = client.refused(
        "create_shared_geometry",
        json!({ "label": "Left", "picks": [pick(&a)] }),
    );
    assert_eq!(taken, said("create_shared_geometry", CommandError::NameConflict("Left".into())));
    assert_eq!(list(&mut client), json!([]), "a refused create changes nothing");
    assert_eq!(client.ok("get_job", json!({}))["can_undo"], json!(true), "the import only");
    client.ok("undo", json!({}));
    assert_eq!(client.ok("get_job", json!({}))["can_undo"], json!(false));
    client.ok("redo", json!({}));

    client.ok("create_shared_geometry", json!({ "label": "Top", "picks": [pick(&a)] }));
    let same = client.refused("rename_shared_geometry", json!({ "name": "Top", "label": "Top" }));
    assert_eq!(same, invalid("rename_shared_geometry", "geometry 'Geometry1' already has that name"));
    let model = client.refused("delete_shared_geometry", json!({ "name": "Left" }));
    assert_eq!(model, invalid("delete_shared_geometry", "'Left' is not a geometry"));
    let unknown = client.refused("delete_shared_geometry", json!({ "name": "Nope" }));
    assert_eq!(unknown, said("delete_shared_geometry", CommandError::NotFound("Nope".into())));
    let rename_model = client.refused("rename_shared_geometry", json!({ "name": "Left", "label": "X" }));
    assert_eq!(rename_model, invalid("rename_shared_geometry", "'Left' is not a geometry"));
    let rows = list(&mut client);
    assert_eq!(rows.as_array().map(Vec::len), Some(1), "{rows}");
    assert_eq!(rows[0]["name"], json!("Top"));
}

#[test]
fn mcp_shared_geometry_tools_are_listed() {
    let mut client = Client::new();
    let list = client.request("tools/list", json!({}));
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for want in [
        "create_shared_geometry",
        "rename_shared_geometry",
        "delete_shared_geometry",
        "list_shared_geometries",
    ] {
        assert!(names.contains(&want), "missing tool {want}: {names:?}");
    }
}
