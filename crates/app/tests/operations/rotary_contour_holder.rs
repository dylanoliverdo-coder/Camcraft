//! #9098: Rotary Contour with a library holder that takes in a part of
//! the shank. The report's job: a plain hexagon bar on the microARC 4's A
//! line, the catalog's 3 mm ball and the BT30 ER20 at four settings of the
//! shank length and the holder nose. Each one is clear of the part by
//! 25 mm or more, so each one makes the path and verifies. A nose that
//! does come to the part still stops the rings, by name.
//!
//! Provenance: our own fixture and commands. No vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock, SetToolBody};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::rotary_parallel_non_round::MICROARC;

/// The report's bar: corner radius 10 mm, X 0..30, its axis on Y0 Z0.
fn hexagon_bar() -> Vec<Triangle> {
    let p = |k: usize, x: f64| {
        let th = std::f64::consts::FRAC_PI_3 * (k % 6) as f64;
        Point3::new(x, 10.0 * th.cos(), 10.0 * th.sin())
    };
    let (c0, c1) = (Point3::new(0.0, 0.0, 0.0), Point3::new(30.0, 0.0, 0.0));
    (0..6)
        .flat_map(|k| {
            [
                Triangle::new(p(k, 0.0), p(k + 1, 30.0), p(k, 30.0)),
                Triangle::new(p(k, 0.0), p(k + 1, 0.0), p(k + 1, 30.0)),
                Triangle::new(c0, p(k + 1, 0.0), p(k, 0.0)),
                Triangle::new(c1, p(k, 30.0), p(k + 1, 30.0)),
            ]
        })
        .collect()
}

fn contour() -> OpParams {
    OpParams::RotaryContour {
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(0.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 250.0,
        plunge_feed: 250.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: Some([1.0, 0.0, 0.0]),
        picks: Default::default(),
        pass_lead: Default::default(),
    }
}

/// The report's job with a shank of `shank_len` and the holder's nose
/// `nose` above the tip, generated; Err is the refusal. A path that
/// carries a warning which blocks the post fails the test.
fn generated(shank_len: f64, nose: f64) -> Result<Toolpath, String> {
    let world: World = camcraft_app::world::new_world();
    let mut h = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "BN-0300").map(|(_, t)| t).expect("catalog ball");
    assert_eq!((tool.flute_len, tool.shank_len), (9.0, 40.0), "the report's tool");
    tool.shank_len = shank_len;
    h.execute(&world, LoadMachine::builtin(&world, MICROARC).expect("machine"));
    h.execute(&world, AddTool::new(&world, "ball", tool).expect("tool"));
    h.execute(&world, SetToolBody::library(&world, "ball", "BT30 ER20", None, Some(nose)).expect("holder"));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(hexagon_bar())));
    let along_x = Location { rot: camcraft_app::geometry::quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 20.0, height: 30.0 }, along_x).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "Rings", "ball", SrcRef::Entity("part".into()), contour()).expect("create"));
    let cmd = GenerateOperation::new(&world, "Rings").map_err(|e| e.to_string())?;
    h.execute(&world, cmd);
    let op = model::find_by_name(&world, "Rings").expect("op");
    let cached = model::toolpath_of(&world, &op).expect("a cached path");
    let blocking: Vec<_> = cached.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "shank {shank_len}, nose {nose}: {blocking:?}");
    Ok(cached.path)
}

#[test]
fn a_shank_that_goes_into_a_clear_holder_keeps_each_ring() {
    // The report's four rows; before #9098 the second and the third were
    // refused. The holder is clear in each, so the cut is the same.
    let rows = [(40.0, 49.0), (40.0, 48.0), (40.0, 35.0), (26.0, 35.0)];
    let paths = rows.map(|(shank, nose)| generated(shank, nose).unwrap_or_else(|e| panic!("shank {shank}, nose {nose}: {e}")));
    let first = format!("{:?}", paths[0].moves);
    for (row, path) in rows.iter().zip(&paths) {
        assert!(path.moves.len() > 100, "{row:?}: the rings are cut, {} moves", path.moves.len());
        assert!(!path.notes.iter().any(|n| n.contains("shank or holder")), "{row:?}: no ring stops for the holder: {:?}", path.notes);
        assert!(format!("{:?}", path.moves) == first, "{row:?}: a clear holder does not change the cut");
    }
}

#[test]
fn a_holder_at_the_part_is_refused_by_the_holder_not_by_the_part() {
    // The nose 9.5 mm above the tip stands on the bar at each station.
    let err = generated(40.0, 9.5).expect_err("the nose is at the part");
    assert!(err.contains("Rotary Contour found no station the radial ball can finish on the part"), "{err}");
    assert!(err.contains("would bring the stated shank or holder within 0.5 mm of the part"), "{err}");
    assert!(err.contains("check the shank, the holder and its projection"), "{err}");
    assert!(!err.contains("every ring met air"), "{err}");
}
