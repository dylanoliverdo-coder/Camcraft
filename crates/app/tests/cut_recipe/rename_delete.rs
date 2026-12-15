//! #6301: a saved cut recipe can be renamed and deleted (MCP
//! `rename_cut_recipe`, `delete_cut_recipe`, over `cut_recipe::rename` and
//! `cut_recipe::remove`). Both are library file edits: refused by name, and
//! a refusal writes nothing.
//! Provenance: our own tests over this repo's recipe library.

use camcraft_app::cut_recipe;
use camcraft_app::mcp::Server;
use serde_json::json;

use super::{TOOL, call, ok};

fn names(lib: &std::path::Path) -> Vec<String> {
    cut_recipe::load(lib).expect("library reads").into_iter().map(|r| r.name).collect()
}

#[test]
fn cut_recipes_rename_and_delete_by_name() {
    let dir = std::env::temp_dir().join(format!("camcraft-recipes-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let library = dir.join("recipes.camrecipes");
    let lib = library.to_string_lossy().into_owned();

    let mut s = Server::new();
    ok(&mut s, "set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    ok(&mut s, "add_tool", json!({ "catalog": TOOL }));
    ok(&mut s, "add_operation", json!({ "kind": "Face", "tool": TOOL, "name": "Face1" }));
    for name in ["Rough face", "Fine face"] {
        ok(&mut s, "save_cut_recipe", json!({ "operation": "Face1", "name": name, "library": lib }));
    }

    let renamed = ok(&mut s, "rename_cut_recipe", json!({ "recipe": "Rough face", "name": "  Sign face ", "library": lib }));
    assert_eq!(renamed["recipe"], json!("Sign face"), "the new name is trimmed");
    assert_eq!(names(&library), ["Sign face", "Fine face"]);

    for (from, to, says) in [("Sign face", "Fine face", "Fine face"), ("Sign face", "  ", "needs a name"), ("No such", "X", "No such")] {
        let refused = call(&mut s, "rename_cut_recipe", json!({ "recipe": from, "name": to, "library": lib }));
        assert_eq!(refused["isError"], json!(true), "{from} -> {to:?}: {refused}");
        assert!(refused["content"][0]["text"].as_str().is_some_and(|t| t.contains(says)), "{refused}");
    }
    assert_eq!(names(&library), ["Sign face", "Fine face"], "a refused rename writes nothing");

    let deleted = ok(&mut s, "delete_cut_recipe", json!({ "recipe": "Fine face", "library": lib }));
    assert_eq!(deleted["deleted"], json!("Fine face"));
    assert_eq!(names(&library), ["Sign face"]);
    let missing = call(&mut s, "delete_cut_recipe", json!({ "recipe": "Fine face", "library": lib }));
    assert_eq!(missing["isError"], json!(true), "a second delete is refused by name: {missing}");
    assert_eq!(names(&library), ["Sign face"]);
    let _ = std::fs::remove_dir_all(&dir);
}
