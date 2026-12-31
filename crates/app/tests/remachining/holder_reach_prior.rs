//! #96 review, law (c): a shank or holder convicted in material the law
//! read up to the stock top is re-read against what the setup's earlier
//! operations left standing. A contour round a 10 x 10 x 5 part, under a
//! holder that starts 6 mm above the tip: with the block faced down to
//! the part's top first, the holder stands over everything left and the
//! contour is clean; with the block faced only 1 mm it still convicts.
//! Provenance: our own fixtures (carried_verify.rs's part, block, face
//! and contour); no vendor material consulted.
//!
//! Gate map: covers sim::verify (prior::acquit_reach_by_prior) and
//! app::operation (generate's re-read against the program ahead).
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0600-4FL";

fn contour() -> OpParams {
    OpParams::Contour {
        tilt: None,
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::fixed(12.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: camcraft_app::machining2d::Side::Auto,
        lead: camcraft_app::machining2d::Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        floor_stock: 0.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The part (0..10)^2 x [0, 5] in a 30-wide block Z -5..10 that Face1
/// faces to `cut`, then Op2's contour round it (levels Z 2.5 and 0)
/// under a holder 6 mm above the tip - below the block's top at Z 10.
fn shank_hits(cut: f64) -> Vec<Warning> {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))),
    );
    let at = Location {
        pos: Point3::new(5.0, 5.0, -5.0),
        ..Default::default()
    };
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 30.0,
                dy: 30.0,
                dz: 15.0,
            },
            at,
        )
        .expect("stock"),
    );
    let t = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("tool");
    let short = Tool {
        flute_len: 4.0,
        shank_d: t.diameter,
        shank_len: 2.0,
        holder_d: 30.0,
        holder_len: 20.0,
        ..t
    };
    h.execute(&world, AddTool::new(&world, TOOL, short).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(cut)).expect("face"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Face1").expect("generate the face"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Op2",
            TOOL,
            SrcRef::Entity("part".into()),
            contour(),
        )
        .expect("contour"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Op2").expect("generate the contour"),
    );
    let tp = model::find_by_name(&world, "Op2")
        .and_then(|e| model::toolpath_of(&world, &e))
        .expect("cached");
    tp.warnings
        .into_iter()
        .filter(|w| matches!(w, Warning::ShankHit { .. }))
        .collect()
}

#[test]
fn a_holder_over_what_the_program_ahead_left_is_clean() {
    assert_eq!(shank_hits(5.0), Vec::new());
}

#[test]
fn a_holder_in_material_still_standing_is_convicted() {
    assert!(!shank_hits(9.0).is_empty());
}

/// The earlier face leaves the slab at Z 16. The second face runs at
/// Z 10: its same-diameter shank enters the slab, while its holder starts
/// at Z 22 above every prior column. Only the solid law sees this shank.
#[test]
fn a_shank_in_the_part_stays_convicted_when_its_holder_is_over_the_prior() {
    use camcraft_app::cl::MoveKind;
    use camcraft_app::geometry::Mesh;

    let world = new_world();
    let mut h = History::default();
    let mut facets = cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))
        .facets
        .to_vec();
    facets.extend(
        cube(
            Point3::new(-20.0, -20.0, 15.0),
            Point3::new(20.0, 20.0, 16.0),
        )
        .facets
        .iter()
        .cloned(),
    );
    h.execute(
        &world,
        ImportModel::from_mesh("part", Mesh::from_facets(facets)),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 60.0,
                dy: 60.0,
                dz: 22.0,
            },
            Location {
                pos: Point3::new(0.0, 0.0, -2.0),
                ..Default::default()
            },
        )
        .expect("stock"),
    );
    let t = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(
        &world,
        AddTool::new(&world, TOOL, t.clone()).expect("face tool"),
    );
    let short = Tool {
        flute_len: 2.0,
        shank_d: t.diameter,
        shank_len: 10.0,
        holder_d: 30.0,
        holder_len: 20.0,
        ..t
    };
    h.execute(
        &world,
        AddTool::new(&world, "short", short).expect("short tool"),
    );
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(16.0)).expect("prior face"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Face1").expect("generate prior face"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Op2",
            "short",
            SrcRef::Entity("part".into()),
            face(10.0),
        )
        .expect("face under slab"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Op2").expect("generate face under slab"),
    );
    let tp = model::find_by_name(&world, "Op2")
        .and_then(|e| model::toolpath_of(&world, &e))
        .expect("cached");
    assert!(
        tp.warnings
            .iter()
            .any(|w| matches!(w, Warning::ShankHit { at, part: true, .. }
            if tp.path.moves.get(*at).is_some_and(|m| m.kind != MoveKind::Rapid))),
        "the solid law's feed shank collision must survive the reach reread: {:?}",
        tp.warnings,
    );
}
