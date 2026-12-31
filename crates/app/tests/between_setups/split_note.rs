//! #7055: a post that writes one file per setup says so - not "one per
//! machine and post" - and names each file with its setups, machine and
//! post, and the file the viewer shows. The MCP answer names the split.
//! Provenance: our own fixtures over our own commands; no vendor material.

use super::{choose, doc, mcp, tmp};
use camcraft_app::posting::{self, SplitKind};
use camcraft_app::project;
use camcraft_app::schema::BetweenSetups;
use serde_json::json;

#[test]
fn one_file_per_setup_on_one_machine_and_post_is_named_as_a_split_per_setup() {
    let (world, mut h) = doc();
    choose(&world, &mut h, BetweenSetups::FilePerSetup);
    let dir = tmp("split-note");
    let files = posting::post_mounts(&world, &dir.join("prog.nc")).expect("posts one file per setup");
    assert_eq!(files.len(), 2, "one file per setup");
    assert_eq!(files[0].mount.machine, files[1].mount.machine, "the fixture: one machine for both setups");
    assert_eq!(files[0].mount.post, files[1].mount.post, "the fixture: one post for both setups");
    let kind = posting::split_kind(&world);
    assert_eq!(kind, SplitKind::PerSetup);
    let note = posting::posted_files_note(kind, &files, "mm");
    assert!(note.starts_with("posted 2 file(s) in mm, one per setup: "), "{note}");
    assert!(!note.contains("machine and post"), "the split is per setup: {note}");
    let name = |i: usize| files[i].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for (i, setup) in [(0, "Setup1"), (1, "Setup2")] {
        let named = format!("{} = {setup} (", name(i));
        assert!(note.contains(&named), "file {i} named with its setup, machine and post: {note}");
    }
    assert!(note.contains(&format!("the viewer shows {}", name(0))), "{note}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_mcp_post_answer_names_a_split_per_setup() {
    let (world, _h) = doc();
    let dir = tmp("split-note-mcp");
    let file = dir.join("job.camproj");
    project::save(&world, &file).expect("save");
    let mut server = camcraft_app::mcp::Server::new();
    let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    server.handle(&init).expect("the server answers");
    let (refused, body) = mcp(&mut server, "open_project", json!({ "path": file.to_string_lossy() }));
    assert!(!refused, "{body}");
    let out = dir.join("mcp.nc").to_string_lossy().into_owned();
    let (refused, body) = mcp(&mut server, "post", json!({ "output": out, "post": "Fanuc", "between_setups": "file-per-setup" }));
    assert!(!refused, "{body}");
    assert_eq!(body["split"], json!("per_setup"), "{body}");
    let _ = std::fs::remove_dir_all(&dir);
}
