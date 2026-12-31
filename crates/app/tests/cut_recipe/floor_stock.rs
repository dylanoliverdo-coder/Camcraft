//! #4718: recipe libraries preserve signed floor stock across file versions.
//! Gate map: covers camcraft_app::cut_recipe, camcraft_app::commands,
//! camcraft_app::operation and camcraft_app::project.
//! Provenance: synthetic stock made by the tests.

#[path = "floor_stock_fixture.rs"]
mod fixture;

use std::path::Path;

use camcraft_app::commands::{ApplyCutRecipe, History};
use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::project;
use camcraft_app::world::new_world;
use fixture::{BASE_LIBRARY, CASES, HEAD_LIBRARY, TOOL, assert_cut, create, document, generate, params, witness_dir, witness_done};
use serde_json::Value;

fn with_floor(kind: OpType, allowance: f64) -> OpParams {
    let mut params = params(kind);
    match &mut params {
        OpParams::Face { floor_stock, .. }
        | OpParams::Pocket { floor_stock, .. }
        | OpParams::Contour { floor_stock, .. } => *floor_stock = allowance,
        _ => panic!("operation has no floor allowance"),
    }
    params
}

fn recipe(kind: OpType, name: &str, allowance: f64) -> CutRecipe {
    CutRecipe { name: name.into(), tool: TOOL.into(), material: None, params: with_floor(kind, allowance), spindle_rpm: None, open_feeds: Default::default()}
}

fn version(text: &str) -> u64 {
    let doc: Value = serde_json::from_str(text).expect("recipe JSON");
    doc["version"].as_u64().expect("version")
}

fn saved_version(path: &Path) -> u64 {
    version(&std::fs::read_to_string(path).expect("saved library"))
}

#[test]
fn recipe_writer_selects_version_for_each_sign_and_mixed_libraries() {
    assert_eq!(version(&cut_recipe::to_text(&[]).expect("empty library")), 1);
    for (kind, name, _) in CASES {
        for (allowance, expected) in [(0.0, 1), (-0.0, 1), (0.5, 2), (-0.5, 2)] {
            let row = recipe(kind, name, allowance);
            let text = cut_recipe::to_text(std::slice::from_ref(&row)).expect("single recipe");
            assert_eq!(version(&text), expected, "{name} allowance {allowance}: recipe envelope version");
            assert_eq!(text.contains("\"floor_stock\""), allowance != 0.0);
            assert_eq!(cut_recipe::parse(&text).expect("read either version"), [row]);
        }
    }

    let mut mixed = [
        recipe(OpType::Face, "Face", 0.0),
        recipe(OpType::Pocket, "Pocket", -0.0),
        recipe(OpType::Contour, "Contour", -0.5),
    ];
    for _ in 0..mixed.len() {
        let text = cut_recipe::to_text(&mixed).expect("mixed library");
        assert_eq!(version(&text), 2, "one nonzero recipe versions the entire library");
        assert_eq!(cut_recipe::parse(&text).expect("read the mixed library"), mixed);
        mixed.rotate_left(1);
    }
}

#[test]
fn recipe_reader_refuses_an_unknown_version_by_name() {
    let row = recipe(OpType::Face, "Face", 0.0);
    let text = cut_recipe::to_text(&[row]).expect("library");
    let mut doc: Value = serde_json::from_str(&text).expect("recipe JSON");
    doc["version"] = 5.into();
    let refusal = cut_recipe::parse(&doc.to_string()).expect_err("unknown version");
    assert_eq!(refusal, "cut recipe library version Some(5) is not 1, 2, 3 or 4");
}

#[test]
fn adding_and_replacing_recipes_updates_the_library_version() {
    let dir = tempfile::tempdir().expect("recipe folder");
    let path = cut_recipe::library_path(dir.path());
    for (kind, name, allowance, replace, expected) in [
        (OpType::Face, "Face", 0.0, false, 1),
        (OpType::Pocket, "Pocket", 0.5, false, 2),
        (OpType::Contour, "Contour", -0.5, false, 2),
        (OpType::Pocket, "Pocket", 0.0, true, 2),
        (OpType::Contour, "Contour", -0.0, true, 1),
        (OpType::Face, "Face", 0.5, true, 2),
        (OpType::Face, "Face", 0.0, true, 1),
    ] {
        cut_recipe::add(&path, recipe(kind, name, allowance), replace).expect("write the library");
        assert_eq!(saved_version(&path), expected, "{name} allowance {allowance} after replace={replace}");
        let row = cut_recipe::find(&path, name).expect("load the written recipe");
        let expected = if allowance == 0.0 { 0.0 } else { allowance };
        assert_eq!(row.params.floor_stock().expect("floor stock").to_bits(), expected.to_bits());
    }
    assert_eq!(cut_recipe::load(&path).expect("final library").len(), CASES.len());
}

#[test]
fn signed_recipe_floor_stock_keeps_the_original_cut_path() {
    for (kind, name, _) in CASES {
        for (allowance, expected) in [(0.5, 4.5), (-0.5, 3.5)] {
            let (world, mut history) = document();
            create(&world, &mut history, name, with_floor(kind, allowance));
            let original = generate(&world, &mut history, name);
            assert_cut(&original, name, expected);
            let captured = CutRecipe::capture(&world, name, name).expect("capture signed recipe");

            let dir = tempfile::tempdir().expect("recipe folder");
            let file = cut_recipe::library_path(dir.path());
            cut_recipe::add(&file, captured.clone(), false).expect("save captured recipe");
            assert_eq!(saved_version(&file), 2);
            let loaded = cut_recipe::find(&file, name).expect("load captured recipe");
            assert_eq!(loaded, captured);
            assert_eq!(loaded.params.floor_stock(), Some(allowance));

            let (target, mut history) = document();
            let apply = ApplyCutRecipe::new(&target, &loaded, name, SrcRef::Stock).expect("apply to separate stock");
            history.execute(&target, apply);
            let actual = generate(&target, &mut history, name);
            assert_cut(&actual, name, expected);
            assert_eq!(actual, original, "{name} allowance {allowance}");
        }
    }
}

#[test]
#[ignore = "write a genuine head fixture for the base reader in a dedicated witness directory"]
fn write_v2_library_for_base_reader() {
    let Some(dir) = witness_dir() else { return };
    let (world, mut history) = document();
    create(&world, &mut history, "Face", with_floor(OpType::Face, 0.5));
    let row = CutRecipe::capture(&world, "Face", "Face").expect("capture v2 recipe");
    let path = dir.join(HEAD_LIBRARY);
    assert!(!path.exists(), "use a fresh witness directory");
    cut_recipe::add(&path, row, false).expect("save v2 library for older reader");
    assert_eq!(saved_version(&path), 2);
    witness_done("write_v2_library_for_base_reader");
}

#[test]
#[ignore = "compare with files and cached moves written by the actual base revision"]
fn base_files_keep_zero_floor_stock_and_base_paths() {
    let Some(dir) = witness_dir() else { return };
    let library = dir.join(BASE_LIBRARY);
    let base_bytes = std::fs::read(&library).expect("base writer's bytes");
    for zero in [0.0, -0.0] {
        let rows = CASES.map(|(kind, name, _)| recipe(kind, name, zero));
        let actual = cut_recipe::to_text(&rows).expect("head zero library");
        assert_eq!(actual.as_bytes(), base_bytes, "{zero:?}: the legacy library bytes must match");
    }

    for (_, name, file) in CASES {
        let world = new_world();
        project::load(&world, &dir.join(file)).expect("read base-written project");
        let entity = model::find_by_name(&world, name).expect("base operation");
        let op = model::operation_of(&world, &entity).expect("project parameters");
        assert_eq!(op.params.floor_stock().expect("floor stock").to_bits(), 0, "{name}: project default");
        let expected = model::toolpath_of(&world, &entity).expect("base moves").path;
        assert_cut(&expected, name, 4.0);
        let regenerated = generate(&world, &mut History::default(), name);
        assert_eq!(regenerated.moves, expected.moves, "{name}: project moves");

        let row = cut_recipe::find(&library, name).expect("read base-written recipe");
        assert_eq!(row.params.floor_stock().expect("floor stock").to_bits(), 0, "{name}: recipe default");
        let (target, mut history) = document();
        let apply = ApplyCutRecipe::new(&target, &row, name, SrcRef::Stock).expect("apply old recipe");
        history.execute(&target, apply);
        let actual = generate(&target, &mut history, name);
        assert_eq!(actual.moves, expected.moves, "{name}: recipe moves");
    }
    witness_done("base_files_keep_zero_floor_stock_and_base_paths");
}
