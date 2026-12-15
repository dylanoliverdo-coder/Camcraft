//! #1867: a drawn DXF chain gives no permission to cut a kept part. A
//! sketch-only pocket keeps every part in its setup, at generation and at
//! the post. A part added after generation blocks the post by name.
//! Provenance: synthetic ASCII DXF fixtures and planar geometry.
//!
//! Gate map: covers app::operation (area_sketch, generate, kept_rejudge,
//! keep_law), app::posting_sim, app::posting, app::stock_sim.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, ImportModel, SetStock,
};
use camcraft_app::geometry::sketch_chains::ChainId;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpStatus, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::sketch;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use super::{run, tmp_dir, write_dxf};

/// A 4 mm endmill, tool radius 2 mm.
const TOOL: &str = "EM-0400-2FL";
/// The sheet top, mm. The pocket floor is 3 mm below it.
const TOP: f64 = 10.0;
/// The tool radius, mm.
const RADIUS: f64 = 2.0;

/// A sheet of 300 x 240 x 10 mm, the tool, and the DXF profile "kept"
/// (file `kept.dxf`) drawn as `dxf`.
fn sheet_with(tag: &str, dxf: &str) -> (World, History) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut h = History::default();
    let shape = StockShape::Box { dx: 300.0, dy: 240.0, dz: TOP };
    run(&world, &mut h, SetStock::new(&world, shape, Location::default()), "sheet stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    run(&world, &mut h, AddTool::new(&world, TOOL, tool), "tool");
    let path = write_dxf(&dir, "kept.dxf", dxf);
    run(&world, &mut h, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "import dxf");
    (world, h)
}

/// One closed rectangle on layer "cut", with the group codes that
/// `plate_dxf` uses.
fn rect_dxf(x0: f64, y0: f64, x1: f64, y1: f64) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n\
         10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n\
         0\nENDSEC\n0\nEOF\n"
    )
}

/// The one closed chain of the profile "kept" on layer "cut".
fn rect_chain(world: &World) -> ChainId {
    let (_, sk) = sketch::find(world, "kept").expect("kept sketch");
    let cut = sk.data.chains().by_layer("cut");
    assert_eq!(cut.len(), 1, "one closed rectangle on layer cut");
    cut[0].id()
}

/// The source that picks the chain `chain` of the profile "kept".
fn picked(chain: ChainId) -> SrcRef {
    SrcRef::Selection(vec![GeoSel { entity: "kept".into(), feature: FeatureSel::SketchChain(chain) }])
}

/// A 2D Pocket from its seed. Heights come from the sheet top: clearance
/// 10 mm, floor 3 mm down. The seeded retract is cleared, since it reads
/// model heights that a DXF setup refuses.
fn pocket() -> OpParams {
    let mut params = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, .. } = &mut params {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = None;
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -3.0);
    }
    params
}

/// Create the pocket "P" over `src`.
fn create_pocket(world: &World, h: &mut History, src: SrcRef) {
    run(world, h, CreateOperation::new(world, "P", TOOL, src, pocket()), "create pocket");
}

/// The XYZ of each feed move of the cached path of "P".
fn feed_points(world: &World) -> Vec<(f64, f64, f64)> {
    let e = model::find_by_name(world, "P").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    tp.path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .map(|m| (m.to.x, m.to.y, m.to.z))
        .collect()
}

/// The pocket is Ok, clean, cuts inside the 60 x 40 rectangle shrunk by
/// the tool radius, and reaches the floor (sheet top minus 3 mm).
fn assert_clean_cut(world: &World) {
    let e = model::find_by_name(world, "P").expect("op");
    assert_eq!(operation::status_of(world, &e), OpStatus::Ok, "the pocket is Ok");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    let blocking: Vec<_> = tp.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "a clean generation: {blocking:?}");
    let pts = feed_points(world);
    assert!(!pts.is_empty(), "the pocket cuts");
    let slack = 1e-3;
    for (x, y, _) in &pts {
        assert!(
            *x >= RADIUS - slack && *x <= 60.0 - RADIUS + slack && *y >= RADIUS - slack && *y <= 40.0 - RADIUS + slack,
            "a cut point outside the shrunk rectangle: ({x}, {y})"
        );
    }
    let floor = pts.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    assert!((floor - (TOP - 3.0)).abs() < 1e-6, "the lowest cut is the floor: {floor}");
}

fn nc(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-1867-kept-{tag}-{}.nc", std::process::id()))
}

/// The post writes a program for the setup.
fn assert_posts(world: &World, tag: &str) {
    let out = nc(tag);
    let _ = std::fs::remove_file(&out);
    posting::post_setup(world, &out).unwrap_or_else(|e| panic!("{tag}: posts: {e}"));
    assert!(out.exists(), "{tag}: the program was written");
    let _ = std::fs::remove_file(&out);
}

/// The post is refused, naming `op` and `part`, and nothing is written.
fn assert_refused_by_name(world: &World, tag: &str, op: &str, part: &str) {
    let out = nc(tag);
    let _ = std::fs::remove_file(&out);
    let err = posting::post_setup(world, &out).expect_err("a cut into a kept part never posts");
    assert!(err.contains("post blocked"), "{tag}: {err}");
    assert!(err.contains(&format!("{op} now cuts part '{part}'")), "{tag}: refused by name: {err}");
    assert!(err.contains("regenerate"), "{tag}: {err}");
    assert!(!out.exists(), "{tag}: blocked output is never written");
}

#[test]
fn a_kept_part_under_a_sketch_pocket_blocks_the_post() {
    let (world, mut h) = sheet_with("kept-under", &rect_dxf(0.0, 0.0, 60.0, 40.0));
    // A solid part under the picked rectangle, present before generation.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(10.0, 10.0, 0.0), Point3::new(50.0, 30.0, TOP))));
    create_pocket(&world, &mut h, picked(rect_chain(&world)));
    run(&world, &mut h, GenerateOperation::new(&world, "P"), "generate pocket");
    // Generation finds the cut into the part. It is a blocking warning on the op.
    let e = model::find_by_name(&world, "P").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    assert!(tp.warnings.iter().any(|w| w.blocks_post()), "generation finds the cut into the kept part");
    // The post refuses, and names the op by its own warning.
    let out = nc("kept-under");
    let _ = std::fs::remove_file(&out);
    let err = posting::post_setup(&world, &out).expect_err("a cut into a kept part never posts");
    // The program simulation is the first judge that blocks this post.
    assert!(err.contains("post blocked"), "{err}");
    assert!(err.contains("gouge: program cuts below the model"), "refused by the program sim: {err}");
    assert!(!out.exists(), "blocked output is never written");
}

#[test]
fn a_part_added_after_generation_is_a_gouge_and_blocks_the_post() {
    let (world, mut h) = sheet_with("kept-added", &rect_dxf(0.0, 0.0, 60.0, 40.0));
    create_pocket(&world, &mut h, picked(rect_chain(&world)));
    run(&world, &mut h, GenerateOperation::new(&world, "P"), "generate pocket");
    assert_clean_cut(&world);
    assert_posts(&world, "added-before");
    // The part lands under the pocket after generation. The pocket is not regenerated.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(10.0, 10.0, 0.0), Point3::new(50.0, 30.0, TOP))));
    let e = model::find_by_name(&world, "P").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok, "the added part does not stale the pocket");
    // The program sim finds the cut in the added part.
    let sim = simulate_document(&world).expect("the program sim judges the sheet");
    assert!(sim.dev.gouge_cells > 0, "the sim finds the pocket in the added part");
    assert_refused_by_name(&world, "added", "P", "part");
}

#[test]
fn a_part_added_clear_of_the_sketch_pocket_still_posts() {
    let (world, mut h) = sheet_with("kept-clear", &rect_dxf(0.0, 0.0, 60.0, 40.0));
    create_pocket(&world, &mut h, picked(rect_chain(&world)));
    run(&world, &mut h, GenerateOperation::new(&world, "P"), "generate pocket");
    assert_clean_cut(&world);
    assert_posts(&world, "clear-before");
    // A part 40 mm clear of the rectangle, added after generation.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(100.0, 100.0, 0.0), Point3::new(120.0, 120.0, TOP))));
    let e = model::find_by_name(&world, "P").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok, "the added part does not stale the pocket");
    assert_posts(&world, "clear-added");
}
