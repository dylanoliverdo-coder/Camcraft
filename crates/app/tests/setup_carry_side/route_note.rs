//! #9084: the turned-stock handover note (`side_on_note`) follows the same
//! route into the first cut as `walk` does, when an earlier setup's block
//! changed so the third setup's stock copy is old.
//! Provenance: our own fixtures over plain re-clamp practice.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::SrcRef;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::{AlignPreset, parts_facets_in};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use super::{HANDOVER, TOOL, face};

fn part_top_in(world: &World, setup: &str) -> f64 {
    let tris = parts_facets_in(world, Some(setup));
    tris.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max)
}

/// Setup1 has a block and no operation. Setup2 is turned X -90 degrees,
/// takes the stock of Setup1, and has no operation. Setup3 takes the stock
/// of Setup2 and has the first cut. Setup1's block then changes so Setup3's
/// copy is old.
fn three_setup_document(turn_setup3: Option<AlignPreset>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [-90.0, 0.0, 0.0]).expect("turn Setup2"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup3"));
    if let Some(preset) = turn_setup3 {
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup3", preset).expect("turn Setup3"));
    }
    // Change Setup1's block after the other setups exist so Setup3's copy is old.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 64.0, dz: 22.0 }, at).expect("grow Setup1 stock"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate Setup3"));
    let top = part_top_in(&world, "Setup3");
    let op = CreateOperation::new(&world, "Face3", TOOL, SrcRef::Entity("part".into()), face(top)).expect("create Face3");
    h.execute(&world, op);
    h.execute(&world, GenerateOperation::new(&world, "Face3").expect("generate Face3"));
    (world, h)
}

/// #9084: Setup3 is flipped X 180 degrees against Setup1. The stock walk
/// carries directly from Setup1 into Setup3 and skips Setup2, so the
/// verdict clause must carry no turned-stock handover note.
#[test]
fn flipped_third_setup_skips_turned_middle_setup_and_reports_no_handover() {
    let (world, _h) = three_setup_document(Some(AlignPreset::FlipX));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    assert_eq!(setup_stock::effective(&world, "Setup3"), Some(StockSource::FromPrevious));
    simulate_document(&world).expect("the simulation judges the program");
    let clause = camcraft_app::posting::sim_clause(&world);
    assert_eq!(clause.problem, None);
    let line = clause.not_judged.unwrap_or_default();
    assert!(!line.contains(HANDOVER), "unexpected handover note: {line}");
}

/// #9084: Setup3 is not turned against Setup1. Because Setup3's copy is old,
/// the stock walk goes through Setup2 (X -90 degrees), so the handover note
/// is kept.
#[test]
fn unturned_third_setup_walks_through_turned_middle_setup_and_keeps_handover() {
    let (world, _h) = three_setup_document(None);
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    assert_eq!(setup_stock::effective(&world, "Setup3"), Some(StockSource::FromPrevious));
    simulate_document(&world).expect("the simulation judges the program");
    let clause = camcraft_app::posting::sim_clause(&world);
    assert_eq!(clause.problem, None);
    let line = clause.not_judged.expect("the handover note is kept");
    assert!(line.contains(HANDOVER), "missing handover note: {line}");
}
