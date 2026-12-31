//! #4718 cross-revision witnesses. This target also compiles on the base.
//! Gate map: covers camcraft_app::cut_recipe, camcraft_app::operation and
//! camcraft_app::project.
//! Provenance: synthetic stock and the production writers and readers.

#[path = "cut_recipe/floor_stock_fixture.rs"]
mod fixture;

use camcraft_app::cut_recipe::{self, CutRecipe, LibraryError};
use camcraft_app::operation::OpType;
use camcraft_app::project;
use fixture::{BASE_LIBRARY, CASES, HEAD_LIBRARY, assert_cut, create, document, generate, params, witness_dir, witness_done};
use serde_json::Value;

#[test]
#[ignore = "run on the base revision to record the legacy files and moves"]
fn write_version_one_library_and_projects() {
    let Some(dir) = witness_dir() else { return };
    let mut recipes = Vec::new();
    for (kind, name, file) in CASES {
        let (world, mut history) = document();
        create(&world, &mut history, name, params(kind));
        let path = generate(&world, &mut history, name);
        assert_cut(&path, name, 4.0);
        let text = project::save_text(&world).expect("base project writer");
        assert!(!text.contains("\"floor_stock\""));
        std::fs::write(dir.join(file), text).expect("record base project and its cached moves");
        recipes.push(CutRecipe::capture(&world, name, name).expect("capture base recipe"));
    }
    let text = cut_recipe::to_text(&recipes).expect("base recipe writer");
    let doc: Value = serde_json::from_str(&text).expect("base recipe JSON");
    assert_eq!(doc["version"].as_u64(), Some(1));
    assert!(!text.contains("\"floor_stock\""));
    std::fs::write(dir.join(BASE_LIBRARY), text).expect("record base recipe bytes");
    witness_done("write_version_one_library_and_projects");
}

#[test]
#[ignore = "run on the base revision against an actual head-written v2 library"]
fn version_two_is_refused_without_an_append_or_replacement() {
    let Some(dir) = witness_dir() else { return };
    let file = dir.join(HEAD_LIBRARY);
    let text = std::fs::read_to_string(&file).expect("head recipe library");
    let doc: Value = serde_json::from_str(&text).expect("head recipe JSON");
    assert_eq!(doc["version"].as_u64(), Some(2));
    assert_eq!(doc["recipes"][0]["params"]["face"]["floor_stock"].as_f64(), Some(0.5));
    let why = "cut recipe library version Some(2) is not 1";
    assert_eq!(cut_recipe::parse(&text), Err(why.into()));
    assert_eq!(cut_recipe::load(&file), Err(LibraryError::Refused(why.into())));
    assert_eq!(cut_recipe::find(&file, "Face"), Err(LibraryError::Refused(why.into())));
    assert_eq!(std::fs::read(&file).expect("existing library"), text.as_bytes(), "lookup changed the library bytes");

    let (world, mut history) = document();
    create(&world, &mut history, "Face", params(OpType::Face));
    for (name, replace) in [("Another Face", false), ("Face", true)] {
        let recipe = CutRecipe::capture(&world, "Face", name).expect("base recipe");
        assert_eq!(cut_recipe::add(&file, recipe, replace), Err(LibraryError::Refused(why.into())));
        assert_eq!(std::fs::read(&file).expect("existing library"), text.as_bytes(), "library bytes moved");
    }
    witness_done("version_two_is_refused_without_an_append_or_replacement");
}
