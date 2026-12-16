//! #7102: the cut recipe tools write a library file, so a live call needs
//! the operator's approval (`GateKind::FileWrite`), with a `library`
//! argument and without one (the user's own library). An unapproved live
//! call is refused by name and writes nothing; an approved one works.
//! The sweep of #7102 also gates two other file tools: the STEP profile
//! conversion (its DXF output is a write) and the outline text font read.
//! Provenance: our own tests over this repo's live approval gate.

use camcraft_app::commands::History;
use camcraft_app::cut_recipe;
use camcraft_app::mcp::{answer_live_with, requires_approval, GateKind, LiveGate, LiveOptions};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use super::job;

fn live(world: &World, history: &mut History, tool: &str, args: &Value, gate: LiveGate) -> Value {
    let line = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": tool, "arguments": args }
    })
    .to_string();
    let options = LiveOptions { gate, ..LiveOptions::default() };
    let answer = answer_live_with(world, history, None, &line, &options);
    let reply: Value = serde_json::from_str(&answer.reply.expect("a reply")).expect("json reply");
    reply["result"].clone()
}

fn refused_by_name(result: &Value, tool: &str) {
    assert_eq!(result["isError"], json!(true), "{tool}: {result}");
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains(tool) && text.contains("approval"), "{tool} names the approval: {text}");
}

#[test]
fn cut_recipe_writes_need_live_approval_with_or_without_a_library() {
    for tool in ["save_cut_recipe", "rename_cut_recipe", "delete_cut_recipe"] {
        for args in [json!({ "recipe": "R", "name": "N" }), json!({ "recipe": "R", "name": "N", "library": "/x.camrecipes" })] {
            assert_eq!(requires_approval(tool, &args), Some(GateKind::FileWrite), "{tool} {args}");
        }
    }
    for tool in ["list_cut_recipes", "apply_cut_recipe"] {
        let named = json!({ "recipe": "R", "library": "/x.camrecipes" });
        assert_eq!(requires_approval(tool, &named), Some(GateKind::FilePathAccess), "{tool}");
        assert_eq!(requires_approval(tool, &json!({ "recipe": "R" })), None, "{tool}: the user library is a read");
        assert_eq!(requires_approval(tool, &json!({ "recipe": "R", "library": null })), None, "{tool}");
    }
}

#[test]
fn an_unapproved_live_recipe_write_writes_nothing_and_an_approved_one_works() {
    let dir = std::env::temp_dir().join(format!("camcraft-recipes-live-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let library = dir.join("recipes.camrecipes");
    let lib = library.to_string_lossy().into_owned();
    let (world, mut history) = job();

    let save = json!({ "operation": "Face1", "name": "Sign face", "library": lib });
    refused_by_name(&live(&world, &mut history, "save_cut_recipe", &save, LiveGate::default()), "save_cut_recipe");
    assert!(!library.exists(), "an unapproved save writes no library file");

    let saved = live(&world, &mut history, "save_cut_recipe", &save, LiveGate::allow_once("save_cut_recipe", save.clone()));
    assert_ne!(saved["isError"], json!(true), "an approved save works: {saved}");
    let before = std::fs::read(&library).expect("the approved save wrote the library");

    let rename = json!({ "recipe": "Sign face", "name": "Other", "library": lib });
    let delete = json!({ "recipe": "Sign face", "library": lib });
    for (tool, args) in [("rename_cut_recipe", &rename), ("delete_cut_recipe", &delete)] {
        refused_by_name(&live(&world, &mut history, tool, args, LiveGate::default()), tool);
        assert_eq!(std::fs::read(&library).expect("library"), before, "an unapproved {tool} writes nothing");
        // An approval binds the exact arguments: another library is not approved.
        let other = json!({ "recipe": "Sign face", "name": "Other", "library": dir.join("b.camrecipes").to_string_lossy() });
        refused_by_name(&live(&world, &mut history, tool, args, LiveGate::allow_once(tool, other)), tool);
        assert_eq!(std::fs::read(&library).expect("library"), before, "{tool} under another approval writes nothing");
    }

    let renamed = live(&world, &mut history, "rename_cut_recipe", &rename, LiveGate::allow_once("rename_cut_recipe", rename.clone()));
    assert_ne!(renamed["isError"], json!(true), "an approved rename works: {renamed}");
    let names = |p: &std::path::Path| -> Vec<String> { cut_recipe::load(p).expect("reads").into_iter().map(|r| r.name).collect() };
    assert_eq!(names(&library), ["Other"]);
    let delete = json!({ "recipe": "Other", "library": lib });
    let deleted = live(&world, &mut history, "delete_cut_recipe", &delete, LiveGate::allow_once("delete_cut_recipe", delete.clone()));
    assert_ne!(deleted["isError"], json!(true), "an approved delete works: {deleted}");
    assert!(names(&library).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_step_profile_conversion_and_the_font_read_need_live_approval() {
    let step = json!({ "tool": "T", "step_path": "/h.step" });
    assert_eq!(requires_approval("convert_tool_step_to_profile", &step), Some(GateKind::FilePathAccess));
    let out = json!({ "tool": "T", "step_path": "/h.step", "dxf_out_path": "/h.dxf" });
    assert_eq!(requires_approval("convert_tool_step_to_profile", &out), Some(GateKind::FileWrite));
    let font = json!({ "font": "/f.ttf", "text": "A", "height": 5.0 });
    assert_eq!(requires_approval("insert_outline_text", &font), Some(GateKind::FilePathAccess));
}
