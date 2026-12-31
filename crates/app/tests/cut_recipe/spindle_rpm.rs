//! #7206: a cut recipe keeps the operation's spindle speed override, so an
//! applied recipe cuts at the saved speed and the saved feed (the chip load
//! it was saved with). An op without an override writes no key, an old
//! library without the key still loads, and a stored speed that is not a
//! speed is refused by the recipe's name.
//! Gate map: covers camcraft_app::cut_recipe, camcraft_app::commands
//! (ApplyCutRecipe) and camcraft_app::mcp.
//! Provenance: our own recipe format and MCP contract.

use camcraft_app::commands::{ApplyCutRecipe, CreateOperation};
use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::operation::SrcRef;
use serde_json::{Value, json};

use super::{TOOL, call, face_params, job, ok};

fn applied_rpm(world: &flecs_ecs::prelude::World, name: &str) -> Option<f64> {
    let e = model::find_by_name(world, name).expect("the recipe made an op");
    model::operation_of(world, &e).expect("operation").spindle_rpm
}

#[test]
fn recipe_keeps_the_op_spindle_rpm_and_apply_sets_it_again() {
    let (world, mut history) = job();
    let cmd = CreateOperation::with_spindle_rpm(&world, "Fast", TOOL, SrcRef::Stock, face_params(), Some(7500.0), false);
    history.execute(&world, cmd.expect("op with an override"));
    let recipe = CutRecipe::capture(&world, "Fast", "Fast face").expect("capture");

    let text = cut_recipe::to_text(std::slice::from_ref(&recipe)).expect("write");
    let doc: Value = serde_json::from_str(&text).expect("recipe JSON");
    assert_eq!(doc["recipes"][0]["spindle_rpm"], json!(7500.0), "the library keeps the override: {text}");
    let back = cut_recipe::parse(&text).expect("read");
    assert_eq!(back, vec![recipe.clone()], "the round trip keeps every field");

    let cmd = ApplyCutRecipe::new(&world, &back[0], "Fast2", SrcRef::Stock).expect("apply");
    history.execute(&world, cmd);
    assert_eq!(applied_rpm(&world, "Fast2"), Some(7500.0), "the applied op cuts at the saved speed");
}

#[test]
fn recipe_from_an_op_without_rpm_writes_no_key_and_applies_none() {
    let (world, mut history) = job();
    let recipe = CutRecipe::capture(&world, "Face1", "Plain face").expect("capture");
    let text = cut_recipe::to_text(std::slice::from_ref(&recipe)).expect("write");
    assert!(!text.contains("spindle_rpm"), "no override, no key: {text}");
    let doc: Value = serde_json::from_str(&text).expect("recipe JSON");
    assert_eq!(doc["version"], json!(cut_recipe::VERSION), "a library without overrides keeps version 1");

    let back = cut_recipe::parse(&text).expect("read");
    history.execute(&world, ApplyCutRecipe::new(&world, &back[0], "Face2", SrcRef::Stock).expect("apply"));
    assert_eq!(applied_rpm(&world, "Face2"), None, "the tool's speed stays in force");
}

fn old_library(entry_extra: Value) -> String {
    let (world, _) = job();
    let recipe = CutRecipe::capture(&world, "Face1", "Old face").expect("capture");
    let text = cut_recipe::to_text(std::slice::from_ref(&recipe)).expect("write");
    let mut doc: Value = serde_json::from_str(&text).expect("recipe JSON");
    if let (Some(entry), Some(extra)) = (doc["recipes"][0].as_object_mut(), entry_extra.as_object()) {
        entry.extend(extra.clone());
    }
    doc.to_string()
}

#[test]
fn old_library_entry_without_the_key_still_loads_and_applies_none() {
    let text = old_library(json!({}));
    let doc: Value = serde_json::from_str(&text).expect("recipe JSON");
    assert_eq!(doc["version"], json!(1));
    let back = cut_recipe::parse(&text).expect("an old library loads");
    let (world, mut history) = job();
    history.execute(&world, ApplyCutRecipe::new(&world, &back[0], "Face2", SrcRef::Stock).expect("apply"));
    assert_eq!(applied_rpm(&world, "Face2"), None);
}

#[test]
fn stored_spindle_rpm_that_is_not_a_speed_is_refused_by_name() {
    for bad in [json!(-5.0), json!(0.0), json!("fast"), json!(true)] {
        let text = old_library(json!({ "spindle_rpm": bad }));
        let refusal = cut_recipe::parse(&text).expect_err("a bad stored speed refuses the library");
        assert!(refusal.contains("Old face") && refusal.contains("spindle"), "{bad}: {refusal}");
    }
}

#[test]
fn applying_a_stored_rpm_the_op_cannot_take_is_refused_by_name() {
    let (world, _) = job();
    let mut recipe = CutRecipe::capture(&world, "Face1", "Odd face").expect("capture");
    // A bad speed reaches the command only through a hand-built recipe (the
    // reader refuses it); the command still refuses it by the recipe's name.
    recipe.spindle_rpm = Some(f64::NAN);
    let err = ApplyCutRecipe::new(&world, &recipe, "Face2", SrcRef::Stock).err().expect("refused").to_string();
    assert!(err.contains("Odd face") && err.contains("spindle"), "{err}");
    assert!(model::find_by_name(&world, "Face2").is_none());
    let write = cut_recipe::to_text(std::slice::from_ref(&recipe)).expect_err("a NaN speed is not written");
    assert!(write.contains("Odd face"), "{write}");
}

#[test]
fn recipe_spindle_rpm_rides_the_mcp_save_and_apply() {
    let dir = std::env::temp_dir().join(format!("camcraft-recipes-rpm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let lib = dir.join("recipes.camrecipes").to_string_lossy().into_owned();

    let mut s = Server::new();
    ok(&mut s, "set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    ok(&mut s, "add_tool", json!({ "catalog": TOOL }));
    let params = json!({ "feed": 900.0, "plunge_feed": 300.0, "spindle_rpm": 7500.0 });
    ok(&mut s, "add_operation", json!({ "kind": "Face", "tool": TOOL, "name": "Face1", "params": params }));
    let saved = ok(&mut s, "save_cut_recipe", json!({ "operation": "Face1", "name": "Fast face", "library": lib }));
    assert_eq!(saved["saved"]["spindle_rpm"], json!(7500.0), "{saved}");
    let listed = ok(&mut s, "list_cut_recipes", json!({ "library": lib }));
    assert_eq!(listed["recipes"][0]["spindle_rpm"], json!(7500.0), "{listed}");
    let applied = ok(&mut s, "apply_cut_recipe", json!({ "recipe": "Fast face", "name": "Face2", "library": lib }));
    assert_eq!(applied["operation"], json!("Face2"));

    let job = ok(&mut s, "get_job", json!({}));
    let ops = job["operations"].as_array().expect("operations");
    let face2 = ops.iter().find(|o| o["name"] == json!("Face2")).expect("Face2 in the job");
    assert_eq!(face2["spindle_rpm"], json!(7500.0), "the applied op keeps the saved speed: {face2}");
    assert_eq!(face2["params"]["face"]["feed"], json!(900.0));
    let missing = call(&mut s, "apply_cut_recipe", json!({ "recipe": "No such", "library": lib }));
    assert_eq!(missing["isError"], json!(true));
    let _ = std::fs::remove_dir_all(&dir);
}
