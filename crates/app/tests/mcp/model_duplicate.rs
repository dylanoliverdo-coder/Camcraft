//! #5127: duplicate_model calls the one app command and reports the copy.
//! Provenance: CamCraft's own MCP fixtures.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::{Value, json};
use std::io::Write;

fn linked_part(tag: &str) -> (Client, std::path::PathBuf) {
    let dir = tmp_dir(tag);
    let path = dir.join("part.stl");
    write_box_stl(&path);
    let mut client = Client::new();
    client.ok(
        "import_model",
        json!({ "path": path.display().to_string(), "name": "Part" }),
    );
    (client, path)
}

fn models(client: &mut Client) -> Vec<Value> {
    client.ok("get_job", json!({}))["models"]
        .as_array()
        .expect("models")
        .clone()
}

fn source(rows: &[Value], name: &str) -> Value {
    rows.iter()
        .find(|row| row["name"] == json!(name))
        .expect(name)["source"]
        .clone()
}

#[test]
fn mcp_duplicate_allocates_names_reports_pose_and_undo_redo_are_exact() {
    let (mut client, path) = linked_part("duplicate-basic");
    client.ok(
        "move_model",
        json!({
            "name": "Part",
            "position": [3.0, 4.0, 5.0],
            "rotation": [0.0, 0.0, 0.0, 1.0]
        }),
    );
    let copy = client.ok("duplicate_model", json!({ "name": "Part" }));
    assert_eq!(copy["source"], json!("Part"));
    assert_eq!(copy["copy"], json!("Part (2)"));
    assert_eq!(copy["model"], json!("Part (2)"));
    assert_eq!(copy["origin"], json!([3.0, 4.0, 5.0]));
    assert_eq!(copy["rotation"], json!([0.0, 0.0, 0.0, 1.0]));
    assert_eq!(
        copy["linked_source"]["path"],
        json!(path.display().to_string())
    );
    assert_eq!(
        copy["linked_source"]["sha256"]
            .as_str()
            .expect("digest")
            .len(),
        64
    );

    let explicit = client.ok(
        "duplicate_model",
        json!({ "name": "Part", "new_name": "Spare" }),
    );
    assert_eq!(explicit["model"], json!("Spare"));
    assert!(
        client
            .refused(
                "duplicate_model",
                json!({ "name": "Part", "new_name": "Part (2)" }),
            )
            .contains("already exists")
    );
    client.ok("undo", json!({}));
    assert!(
        !models(&mut client)
            .iter()
            .any(|row| row["name"] == json!("Spare"))
    );
    client.ok("redo", json!({}));
    assert!(
        models(&mut client)
            .iter()
            .any(|row| row["name"] == json!("Spare"))
    );

    client.ok("add_fixture", json!({ "model": "Spare" }));
    let refused = client.refused("duplicate_model", json!({ "name": "Spare" }));
    assert!(refused.contains("ordinary part model"), "{refused}");
}

#[test]
fn mcp_manual_linked_import_updates_all_copies_as_one_undo_step() {
    let (mut client, path) = linked_part("duplicate-linked-import");
    client.ok("duplicate_model", json!({ "name": "Part" }));
    let before = models(&mut client);
    let old_part = source(&before, "Part");
    let old_copy = source(&before, "Part (2)");
    {
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("append");
        writeln!(file).expect("change digest");
        writeln!(file, " ").expect("change digest again");
    }
    let updated = client.ok(
        "import_model",
        json!({ "path": path.display().to_string(), "name": "Part" }),
    );
    assert_eq!(updated["updated_models"], json!(["Part", "Part (2)"]));
    let after = models(&mut client);
    assert_ne!(source(&after, "Part"), old_part);
    assert_ne!(source(&after, "Part (2)"), old_copy);

    client.ok("undo", json!({}));
    let restored = models(&mut client);
    assert_eq!(source(&restored, "Part"), old_part);
    assert_eq!(source(&restored, "Part (2)"), old_copy);
}

#[test]
fn an_explicit_new_import_name_still_creates_another_model() {
    let (mut client, path) = linked_part("duplicate-explicit-import-name");
    let imported = client.ok(
        "import_model",
        json!({ "path": path.display().to_string(), "name": "Alias" }),
    );
    assert_eq!(imported["model"], json!("Alias"));
    assert!(imported.get("updated_models").is_none());
    let rows = models(&mut client);
    assert!(rows.iter().any(|row| row["name"] == json!("Part")));
    assert!(rows.iter().any(|row| row["name"] == json!("Alias")));
}

#[test]
fn a_missing_unrelated_source_does_not_block_a_free_explicit_import_name() {
    let (mut client, path) = linked_part("duplicate-missing-unrelated-source");
    std::fs::remove_file(&path).expect("remove the linked source");
    let fresh = path.with_file_name("fresh.stl");
    write_box_stl(&fresh);
    let imported = client.ok(
        "import_model",
        json!({ "path": fresh.display().to_string(), "name": "Fresh" }),
    );
    assert_eq!(imported["model"], json!("Fresh"));
    assert!(imported.get("updated_models").is_none());
    let rows = models(&mut client);
    assert!(rows.iter().any(|row| row["name"] == json!("Part")));
    assert!(rows.iter().any(|row| row["name"] == json!("Fresh")));
    // #7193: an update of the model whose file is gone relinks it to the
    // new file (it no longer refuses on the missing old link).
    let updated = client.ok(
        "import_model",
        json!({ "path": fresh.display().to_string(), "name": "Part" }),
    );
    assert_eq!(updated["model"], json!("Part"), "{updated}");
    let rows = models(&mut client);
    assert_eq!(
        source(&rows, "Part")["path"],
        json!(fresh.display().to_string())
    );
}

#[test]
fn duplicate_model_is_live_in_the_tool_catalog() {
    let names = camcraft_app::mcp::catalog::tool_names();
    assert!(names.contains(&"duplicate_model"));
    let reference = camcraft_app::mcp::catalog::reference_markdown();
    assert!(reference.contains("| `duplicate_model` |"));
}
