//! #4581: chains of a placed DXF or SVG profile move to another layer
//! (`MoveChainsToLayer`, the `move_profile_chains` MCP tool), and a
//! profile that holds several parts splits into one profile for each part
//! (`SplitSketch`, `split_profile`). Each is one undo step, saves and
//! loads, leaves a dependent operation stale, and is refused by name with
//! no change to the document.
//!
//! Provenance: our own tests over our own commands and tools; the DXF
//! text is hand-built from Autodesk's public ASCII DXF group conventions,
//! the SVG text from the W3C SVG 1.1 element set.
//!
//! Gate map (M4.4): covers app::commands (sketch_edit MoveChainsToLayer,
//! SplitSketch), app::mcp (sketch_tools move_profile_chains,
//! split_profile), app::project (sketch_dto), app::operation (stamp).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{Command, CommandError, CreateSetup, DxfOptions, History, ImportDxf, MoveChainsToLayer, MoveSketch, SetStock, SplitSketch};
use camcraft_app::geometry::sketch_chains::{ChainId, LoopRole};
use camcraft_app::geometry::Point3;
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{model, sketch};

fn rect(layer: &str, x: f64, y: f64, w: f64, h: f64) -> String {
    let (x1, y1) = (x + w, y + h);
    format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x}\n20\n{y}\n10\n{x1}\n20\n{y}\n10\n{x1}\n20\n{y1}\n10\n{x}\n20\n{y1}\n")
}

fn circle(layer: &str, x: f64, y: f64, r: f64) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{r}\n")
}

fn drawing(entities: &[String]) -> String {
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", entities.concat())
}

/// Two plates on one layer `0`, in millimetres: 60 x 40 with a hole, and 40 x 40 with a hole.
fn sheet() -> String {
    drawing(&[rect("0", 10.0, 10.0, 60.0, 40.0), circle("0", 40.0, 30.0, 10.0), rect("0", 100.0, 10.0, 40.0, 40.0), circle("0", 120.0, 30.0, 8.0)])
}

/// Two plates that overlap, and a third one apart: no reading of the parts is safe.
fn crossing() -> String {
    drawing(&[rect("0", 10.0, 10.0, 40.0, 40.0), rect("0", 30.0, 30.0, 40.0, 40.0), rect("0", 100.0, 10.0, 20.0, 20.0)])
}

fn run(world: &World, history: &mut History, cmd: Result<impl Command + 'static, CommandError>, what: &str) {
    history.execute(world, cmd.unwrap_or_else(|e| panic!("{what}: {e}")));
}

/// One setup `Sheet` with a 300 x 240 x 10 stock and the profile `sheet` moved and turned on it.
fn sheet_job(text: &str) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    run(&world, &mut history, CreateSetup::new(&world, Some("Sheet"), None), "Sheet");
    let at = Location { pos: Point3::new(0.0, 0.0, 5.0), ..Default::default() };
    run(&world, &mut history, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 }, at), "stock");
    let options = DxfOptions { name: Some("sheet".into()), ..Default::default() };
    run(&world, &mut history, ImportDxf::from_bytes(&world, Some("Sheet"), "sheet.dxf", text.as_bytes(), &options), "import");
    run(&world, &mut history, MoveSketch::new(&world, "sheet", 12.0, -7.5, 90.0), "move");
    (world, history)
}

fn saved(world: &World) -> String {
    project::save_text(world).expect("the document saves")
}

fn reopened(text: &str) -> World {
    let world = new_world();
    project::open(&world, text).unwrap_or_else(|e| panic!("the file opens: {e}"));
    world
}

fn data(world: &World, name: &str) -> std::sync::Arc<camcraft_app::sketch_data::SketchData> {
    sketch::find(world, name).unwrap_or_else(|| panic!("the profile '{name}'")).1.data
}

fn holes(world: &World, name: &str) -> Vec<ChainId> {
    let is_hole = |c: &&camcraft_app::geometry::sketch_chains::ClosedChain| c.nesting.as_ref().is_ok_and(|n| n.role == LoopRole::Hole);
    data(world, name).chains().closed.iter().filter(is_hole).map(|c| c.id).collect()
}

fn profiles(world: &World) -> Vec<String> {
    sketch::sketches(world).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn chains_move_to_a_new_layer_with_undo_redo_and_a_project_roundtrip() {
    let (world, mut history) = sheet_job(&sheet());
    let before = data(&world, "sheet");
    assert_eq!(before.layers(), ["0"]);
    let picked = holes(&world, "sheet");
    assert_eq!(picked.len(), 2);

    let cmd = MoveChainsToLayer::new(&world, "sheet", &picked, "holes").expect("the holes move");
    let moved = cmd.moved().to_vec();
    assert_eq!(saved(&world), saved(&sheet_job(&sheet()).0), "construction writes nothing");
    history.execute(&world, cmd);
    let after = data(&world, "sheet");
    assert_eq!(after.layers(), ["0", "holes"]);
    assert_eq!(after.chains().by_layer("holes").len(), 2);
    assert_eq!(after.chains().by_layer("0").len(), 2);
    for (from, to) in &moved {
        assert!(picked.contains(from) && after.chains().find(*from).is_none());
        assert_eq!(after.chains().find(*to).map(|c| c.layer().to_owned()).as_deref(), Some("holes"));
    }
    assert_eq!(after.bounds(), before.bounds(), "no coordinate changes");

    // The edit is in the project file: the layers and the chains read back the same.
    let again = reopened(&saved(&world));
    assert_eq!(*data(&again, "sheet"), *after);
    assert_eq!(saved(&again), saved(&world));

    // A new empty layer is stored too.
    run(&world, &mut history, MoveChainsToLayer::new(&world, "sheet", &[], "spare"), "spare");
    assert_eq!(data(&reopened(&saved(&world)), "sheet").layers(), ["0", "holes", "spare"]);

    assert!(history.undo(&world) && history.undo(&world));
    assert_eq!(*data(&world, "sheet"), *before, "undo gives the first drawing, ids included");
    assert!(history.redo(&world));
    assert_eq!(*data(&world, "sheet"), *after);
}

#[test]
fn a_layer_move_is_refused_by_name_and_changes_nothing() {
    let (world, _history) = sheet_job(&sheet());
    let text = saved(&world);
    let picked = holes(&world, "sheet");
    let why = |name: &str, chains: &[ChainId], layer: &str| match MoveChainsToLayer::new(&world, name, chains, layer) {
        Ok(_) => panic!("'{name}' -> '{layer}' must be refused"),
        Err(e) => e.to_string(),
    };
    assert!(why("ghost", &picked, "holes").contains("no entity named 'ghost'"));
    assert!(why("Stock", &picked, "holes").contains("'Stock' is not a DXF profile"));
    let said = why("sheet", &picked, "0");
    assert!(said.contains("DXF profile 'sheet'") && said.contains("already on layer '0'"), "{said}");
    let said = why("sheet", &[ChainId(7)], "holes");
    assert!(said.contains("chain 00000000000000000000000000000007 is not in the drawing"), "{said}");
    assert!(why("sheet", &picked, " ").contains("the layer name is not usable"));
    assert_eq!(saved(&world), text, "a refusal leaves the document as it was");
}

#[test]
fn a_nested_profile_splits_into_parts_with_undo_redo_and_a_project_roundtrip() {
    let (world, mut history) = sheet_job(&sheet());
    let whole = data(&world, "sheet");
    let at = model::find_by_name(&world, "sheet").and_then(|e| model::transform_of(&world, &e)).expect("placement");
    let first = saved(&world);

    let cmd = SplitSketch::new(&world, "sheet").expect("two parts");
    assert_eq!(cmd.parts().collect::<Vec<_>>(), ["sheet part 1", "sheet part 2"]);
    assert_eq!(saved(&world), first, "construction writes nothing");
    history.execute(&world, cmd);
    assert_eq!(profiles(&world), ["sheet part 1", "sheet part 2"], "the first profile is replaced by its parts");

    let (left, right) = (data(&world, "sheet part 1"), data(&world, "sheet part 2"));
    assert_eq!((left.primitives().len(), right.primitives().len()), (5, 5), "four sides and a hole each");
    assert_eq!((left.chains().closed.len(), right.chains().closed.len()), (2, 2));
    assert_eq!(left.bounds().map(|(lo, hi)| (lo.x, hi.x)), Some((10.0, 70.0)));
    assert_eq!(right.bounds().map(|(lo, hi)| (lo.x, hi.x)), Some((100.0, 140.0)));
    assert_eq!(left.primitives().len() + right.primitives().len(), whole.primitives().len(), "no primitive is dropped");
    for name in ["sheet part 1", "sheet part 2"] {
        let (entity, part) = sketch::find(&world, name).expect("a part");
        assert_eq!(part.setup.as_deref(), Some("Sheet"));
        assert_eq!(model::transform_of(&world, &entity), Some(at), "a part lies where the profile lay");
        assert_eq!(part.data.units(), whole.units());
    }

    // The parts are in the project file.
    let again = reopened(&saved(&world));
    assert_eq!(profiles(&again), ["sheet part 1", "sheet part 2"]);
    assert_eq!(*data(&again, "sheet part 2"), *right);
    assert_eq!(saved(&again), saved(&world));

    assert!(history.undo(&world));
    assert_eq!(saved(&world), first, "undo gives the first document");
    assert_eq!(*data(&world, "sheet"), *whole);
    assert!(history.redo(&world));
    assert_eq!(profiles(&world), ["sheet part 1", "sheet part 2"]);
    assert_eq!(*data(&world, "sheet part 1"), *left);

    // A taken name is not written over: the part gets the next free one.
    assert!(history.undo(&world));
    let options = DxfOptions { name: Some("sheet part 1".into()), ..Default::default() };
    run(&world, &mut history, ImportDxf::from_bytes(&world, Some("Sheet"), "other.dxf", sheet().as_bytes(), &options), "other");
    let cmd = SplitSketch::new(&world, "sheet").expect("two parts");
    assert_eq!(cmd.parts().collect::<Vec<_>>(), ["sheet part 1 (2)", "sheet part 2"]);
}

#[test]
fn a_split_is_refused_by_name_and_changes_nothing() {
    let why = |world: &World, name: &str| match SplitSketch::new(world, name) {
        Ok(_) => panic!("the split of '{name}' must be refused"),
        Err(e) => e.to_string(),
    };
    let (world, _history) = sheet_job(&crossing());
    let text = saved(&world);
    let said = why(&world, "sheet");
    assert!(said.contains("DXF profile 'sheet'") && said.contains("cannot be told apart") && said.contains("crosses or touches"), "{said}");
    assert!(why(&world, "ghost").contains("no entity named 'ghost'"));
    assert!(why(&world, "Stock").contains("'Stock' is not a DXF profile"));
    assert_eq!(saved(&world), text, "a refusal leaves the document as it was");

    let one = drawing(&[rect("0", 10.0, 10.0, 60.0, 40.0), circle("0", 40.0, 30.0, 10.0)]);
    let said = why(&sheet_job(&one).0, "sheet");
    assert!(said.contains("one top-level loop"), "{said}");

    let open = drawing(&[rect("0", 10.0, 10.0, 20.0, 20.0), rect("0", 50.0, 10.0, 20.0, 20.0), "0\nLINE\n8\nmarks\n10\n10\n20\n50\n11\n30\n21\n50\n".into()]);
    let said = why(&sheet_job(&open).0, "sheet");
    assert!(said.contains("on layer 'marks' is open"), "{said}");
}

#[path = "sketch_edit/mcp.rs"]
mod mcp;
