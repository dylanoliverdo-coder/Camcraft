//! #8944: a setup with no stock judges fixtures under the box of the parts of
//! the setup; a setup with no stock and no part names the fixtures that it
//! could not judge and holds the post.
//! Provenance: the job of #8329 without `SetStock` and an explicit-hole drill
//! job with no stock and no part; no vendor material consulted.

use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, CreateSetup, DeleteEntity, SetSetupStockSource};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::fixture_stack::{gaps, stack_problems, unjudged};
use camcraft_app::geo2d::Point2;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::{model, setup_align};

use super::*;

/// The job of #8329 without `SetStock`: part 60 x 48 x 12 and a contour to `bottom`.
fn part_without_stock(bottom: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 48.0, 12.0))));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Op", TOOL, SrcRef::Entity("part".into()), contour(bottom)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Op").expect("generates"));
    assert!(model::stock_world_aabb_for(&world, None).is_none(), "no stock");
    (world, h)
}

fn explicit_drill() -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(30.0, 24.0),
            radius: 3.0,
            entry_z: 12.0,
            floor_z: 0.0,
            through: false,
            stepped: false,
        }],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

/// An explicit-hole drill operation in a setup with no stock and no 3D part.
fn drill_without_stock_or_part() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    h.execute(&world, AddTool::new(&world, "DR-0600", tool).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 48.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "Drill", "DR-0600", SrcRef::Stock, explicit_drill()).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill").expect("generates"));
    h.execute(&world, DeleteEntity::new(&world, "Stock").expect("remove stock"));
    assert!(model::stock_world_aabb_for(&world, None).is_none(), "no stock");
    assert!(setup_align::part_aabb_in(&world, None).is_none(), "no part");
    (world, h)
}

/// #8944 table row 1: no stock, plate top at -3.000 (right height) - the
/// fixture collision check blocks the cut into the plate, with no false gap.
#[test]
fn without_stock_a_cut_into_the_plate_at_its_right_height_is_struck() {
    let (world, mut h) = part_without_stock(-4.0);
    block(&world, &mut h);
    plate_at(&world, &mut h, -3.0);
    let problems = posting::verification_gate(&world);
    assert!(problems.iter().any(|p| p.contains("strikes a fixture") && p.contains(PLATE)), "{problems:?}");
    assert_eq!(held(&world), Vec::<String>::new(), "the block stands on the plate");
}

/// #8944 table row 2: no stock, plate top at -5.000 (2 mm low) - the fixture
/// gap check judges under the part box and holds the post by name.
#[test]
fn without_stock_a_plate_modelled_too_low_holds_the_post_under_the_part_box() {
    let (world, mut h) = part_without_stock(-4.0);
    block(&world, &mut h);
    plate_at(&world, &mut h, -5.0);
    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.starts_with("fixture '1-2-3 block'") && p.contains(PLATE) && p.contains("2.000 mm")),
        "the block hangs 2 mm over the plate and nothing holds the post: {problems:?}"
    );
}

/// #8944: with no stock and no part, a setup with no fixtures is not held;
/// once fixtures are present, the check names them and says it could not judge
/// them.
#[test]
fn without_stock_and_without_part_fixtures_are_named_not_judged() {
    let (world, mut h) = drill_without_stock_or_part();
    assert_eq!(unjudged(&world), Vec::new(), "no fixtures on the setup");
    assert_eq!(stack_problems(&world), Vec::<String>::new(), "no fixtures on the setup");

    plate_at(&world, &mut h, -5.0);
    let single = stack_problems(&world);
    assert!(
        single.len() == 1
            && single[0].contains(&format!("fixture '{PLATE}'"))
            && single[0].contains("could not be judged")
            && single[0].contains("no stock and no part"),
        "single fixture must be named: {single:?}"
    );

    block(&world, &mut h);
    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.contains("1-2-3 block")
            && p.contains(PLATE)
            && p.contains("could not be judged")
            && p.contains("no stock and no part")),
        "both fixtures must be named by the gate: {problems:?}"
    );
    assert_eq!(unjudged(&world).len(), 1);
}

/// Setup1 with a 60 x 48 x 12 stock and a drill; Setup2 with carried stock
/// (`StockSource::FromPrevious`, no own stock block), a drill, a 30 x 30 x 3
/// block under the carried stock, and a 12 x 12 in plate at `plate_top`.
fn carried_stock_job(plate_top: f64, with_small_part: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    if with_small_part {
        // Small 10 x 10 part inside the 60 x 48 stock, not over the block (x 15..45, y 9..39).
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 12.0))));
    }
    let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    h.execute(&world, AddTool::new(&world, "DR-0600", tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from prev"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 48.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0600", SrcRef::Stock, explicit_drill()).expect("op1"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("gen1"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    assert!(model::stock_world_aabb_for(&world, Some("Setup2")).is_none(), "Setup2 has no own stock block");
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup2")).is_some(), "Setup2 carries Setup1 stock");
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0600", SrcRef::Stock, explicit_drill()).expect("op2"));
    h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("gen2"));
    let b = Accessory::Block { length: 30.0, width: 30.0, height: 3.0 };
    h.execute(&world, InsertAccessory::new(&world, &b, Some("Setup2"), AccessoryPlacement::At(at(30.0, 24.0, -3.0))).expect("block"));
    let p = plate::preset("12 x 12 in").expect("preset").params();
    h.execute(&world, InsertPlate::new(&world, &p, Some("Setup2"), PlatePlacement::At(at(-122.4, -128.4, plate_top))).expect("plate"));
    (world, h)
}

/// #8944 carried-stock row 1: Setup2 takes stock from Setup1 (no own block,
/// no 3D part) with the plate at -3.0 (right height) -> 0 problems, NOT held
/// as "no stock and no part".
#[test]
fn carried_stock_without_part_at_right_plate_height_has_no_problems() {
    let (world, _h) = carried_stock_job(-3.0, false);
    assert_eq!(unjudged(&world), Vec::new(), "Setup2 carries stock from Setup1");
    assert_eq!(gaps(&world), Vec::new(), "block stands flush on plate");
    assert_eq!(stack_problems(&world), Vec::<String>::new(), "0 stack problems");
}

/// #8944 carried-stock row 3: Setup2 takes stock from Setup1 (no own block)
/// with a small 10 x 10 part not over the block and plate at -5.0 (2 mm low)
/// -> held with "2.000 mm" gap (judged under the carried stock, not missed).
#[test]
fn carried_stock_with_small_part_not_over_block_holds_low_plate_gap() {
    let (world, _h) = carried_stock_job(-5.0, true);
    assert_eq!(unjudged(&world), Vec::new(), "Setup2 carries stock from Setup1");
    let problems = stack_problems(&world);
    assert!(
        problems.len() == 1
            && problems[0].contains("Setup2")
            && problems[0].contains("1-2-3 block")
            && problems[0].contains(PLATE)
            && problems[0].contains("2.000 mm"),
        "expected 2.000 mm gap under carried stock: {problems:?}"
    );
}

/// Setup1 with a 10 x 10 x 12 part inside a 60 x 48 x 12 stock; Setup2 turned
/// over X (`AlignPreset::FlipX`) carrying Setup1's stock (`FromPrevious`, no
/// own stock block). A 30 x 30 x 3 block sits under the turned carried stock
/// outside both Setup1's un-turned stock and the small part, over a plate
/// `plate_gap` mm below the block.
fn turned_carried_stock_job(plate_gap: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 12.0))));
    let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    h.execute(&world, AddTool::new(&world, "DR-0600", tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from prev"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 48.0, dz: 12.0 }, at(0.0, 30.0, 0.0)).expect("stock"),
    );
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0600", SrcRef::Stock, explicit_drill()).expect("op1"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("gen1"));

    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip Setup2"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    assert!(model::stock_world_aabb_for(&world, Some("Setup2")).is_none(), "Setup2 has no own stock block");
    let raw1 = model::stock_world_aabb_for(&world, Some("Setup1")).expect("Setup1 stock");
    let carried = setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("Setup2 carried stock");
    let part2 = setup_align::part_aabb_in(&world, Some("Setup2")).expect("Setup2 part");
    let (bx, by) = (carried.max.x - 15.0, carried.min.y + 15.0);
    assert!(by + 15.0 <= raw1.min.y + 1e-6, "block must lie outside Setup1 raw stock Y: by={by}, raw1={raw1:?}");
    assert!(by + 15.0 <= part2.min.y + 1e-6, "block must lie outside turned part Y: by={by}, part2={part2:?}");

    let drill2 = OpParams::Drill {
        clearance_z: Height::fixed(carried.max.z + 18.0),
        retract_z: None,
        top_z: Height::fixed(carried.max.z),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(bx, by),
            radius: 3.0,
            entry_z: carried.max.z,
            floor_z: carried.min.z,
            through: false,
            stepped: false,
        }],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0600", SrcRef::Stock, drill2).expect("op2"));
    h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("gen2"));
    let b = Accessory::Block { length: 30.0, width: 30.0, height: 3.0 };
    h.execute(&world, InsertAccessory::new(&world, &b, Some("Setup2"), AccessoryPlacement::At(at(bx, by, carried.min.z - 3.0))).expect("block"));
    let p = plate::preset("12 x 12 in").expect("preset").params();
    let plate_top = carried.min.z - 3.0 - plate_gap;
    h.execute(&world, InsertPlate::new(&world, &p, Some("Setup2"), PlatePlacement::At(at(bx - 152.4, by - 152.4, plate_top))).expect("plate"));
    (world, h)
}

/// #8944 turned carried-stock row 1: Setup2 turned over X carrying Setup1's
/// stock, plate flush under the block -> 0 problems.
#[test]
fn turned_carried_stock_at_right_plate_height_has_no_problems() {
    let (world, _h) = turned_carried_stock_job(0.0);
    assert_eq!(unjudged(&world), Vec::new(), "Setup2 carries turned stock from Setup1");
    assert_eq!(gaps(&world), Vec::new(), "block stands flush on plate");
    assert_eq!(stack_problems(&world), Vec::<String>::new(), "0 stack problems");
}

/// #8944 turned carried-stock row 2: Setup2 turned over X carrying Setup1's
/// stock, plate 2 mm low -> held with "2.000 mm" gap (reads Setup2's turned
/// carried stock, not Setup1's raw block).
#[test]
fn turned_carried_stock_holds_low_plate_gap_in_setup2_frame() {
    let (world, _h) = turned_carried_stock_job(2.0);
    assert_eq!(unjudged(&world), Vec::new(), "Setup2 carries turned stock from Setup1");
    let problems = stack_problems(&world);
    assert!(
        problems.len() == 1
            && problems[0].contains("Setup2")
            && problems[0].contains("1-2-3 block")
            && problems[0].contains(PLATE)
            && problems[0].contains("2.000 mm"),
        "expected 2.000 mm gap under turned carried stock in Setup2: {problems:?}"
    );
}
