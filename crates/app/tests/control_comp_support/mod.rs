//! The shared fixture of the control-comp suites (`control_comp.rs`,
//! `control_comp_entry.rs`): the post scripts, the box contour under one
//! compensation mode and entry arm, and the CL stream of a world.
//!
//! Provenance: our own test fixture over the document commands (M13.11).

#![allow(dead_code)] // each test binary uses part of the surface

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::cnc;
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

pub fn post_text(stem: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../assets/posts/{stem}.cps"));
    std::fs::read_to_string(path).expect("post script")
}

pub fn contour_params(comp: Compensation) -> OpParams {
    contour_params_of(comp, camcraft_app::machining3d::Entry3D::Plunge)
}

/// #3891: the fixture's shape - the Perpendicular lead (the Linear shape
/// is refused under control and wear: its dive point rides the ring's own
/// offset line) and the entry arm under test.
pub fn contour_params_of(comp: Compensation, entry: camcraft_app::machining3d::Entry3D) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Perpendicular { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: Links { approach: Approach { compensation: comp, ..Approach::DEFAULT }, ..Links::PLANAR },
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// The posting fixture's box (10 x 10 x 5 at the origin) under one
/// contour with a 6 mm end mill, generated and silent.
pub fn world_with(comp: Compensation) -> (World, History) {
    world_with_entry(comp, camcraft_app::machining3d::Entry3D::Plunge)
}

/// #6262: the one warning a silent Arc-entry Contour may carry is the
/// stand-in dive advice (#5730) for a named axial drop into uncut stock
/// at a wall arc's start. Every other warning (a gouge, a crossing, any
/// hazard) still fails. Returns the warnings that are not that advice,
/// after checking that the advice, when present, is one warning whose
/// dive count matches the named dives in the notes.
pub fn hazards(t: &camcraft_app::cl::Toolpath, w: &[camcraft_app::verify::Warning]) -> Vec<camcraft_app::verify::Warning> {
    use camcraft_app::verify::Warning;
    let named = t.notes.iter().filter(|n| n.contains("axial dive into uncut stock instead")).count();
    let advice: Vec<_> = w.iter().filter(|w| matches!(w, Warning::StandInDive { .. })).collect();
    match advice.as_slice() {
        [] => assert_eq!(named, 0, "a named dive with no StandInDive warning: {:?}", t.notes),
        [Warning::StandInDive { dives, .. }] => assert_eq!(*dives, named, "{:?}", t.notes),
        _ => panic!("more than one StandInDive warning: {advice:?}"),
    }
    w.iter().filter(|w| !matches!(w, Warning::StandInDive { .. })).cloned().collect()
}

/// [`world_with`] under one entry arm (#3891's Arc pin).
pub fn world_with_entry(comp: Compensation, entry: camcraft_app::machining3d::Entry3D) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    // The stock stands to the part's top, Z 5 (#96): the contour's top
    // is 5, so its rapid down to the plunge height (Z 7) is air - the
    // old 10 mm block put that rapid 3 mm into uncut stock.
    let cmd = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 }, Default::default());
    history.execute(&world, cmd.expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    let cmd = CreateOperation::new(&world, "Contour1", "EM-0600-4FL", SrcRef::Entity("part".into()), contour_params_of(comp, entry));
    history.execute(&world, cmd.expect("create contour"));
    history.execute(&world, GenerateOperation::new(&world, "Contour1").expect("generate"));
    let e = model::find_by_name(&world, "Contour1").expect("op");
    let cache = model::toolpath_of(&world, &e).expect("cache");
    let warns = if entry == camcraft_app::machining3d::Entry3D::Arc {
        hazards(&cache.path, &cache.warnings)
    } else {
        cache.warnings.clone()
    };
    assert!(warns.is_empty(), "the fixture generates silent: {:?}", warns);
    (world, history)
}

pub fn stream(world: &World) -> String {
    cnc::serialize(&posting::stream_records(world).expect("records"))
}
