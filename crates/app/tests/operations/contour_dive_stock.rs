//! #5438: 2D Contour dive check against the setup stock footprint.
//! A non-centre-cutting tool whose lead-in or vertical-arc axial drop
//! starts in air with its entire disc clear of the setup stock outline
//! feeds down and enters along the lead; a dive whose disc overlaps the
//! stock (or has no known stock footprint) is still refused by name.
//!
//! Provenance: published CAM practice (axial plunges by non-centre-cutting
//! cutters only clear of stock); our own fixtures.
//!
//! Gate map: covers app::operation (generate, plunge_solid),
//! motion::machining2d (contour_step, contour_entry, contour_link),
//! motion::plunge_law, sim::verify.

use flecs_ecs::prelude::World;

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::world::new_world;
use camcraft_motion::approach::CENTER_CUT_REFUSAL;

pub(super) const TOOL: &str = "FM-D50-R4";

/// 101 x 151 x 108 box stock (`[-50.5, 50.5] x [-75.5, 75.5] x [0, 108]`)
/// around an 80 x 133 boss (`[-40, 40] x [-66.5, 66.5] x [0, 108]`) with a
/// non-centre-cutting D50 R4 face mill.
fn setup_world(with_stock: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let boss = cube(
        Point3::new(-40.0, -66.5, 0.0),
        Point3::new(40.0, 66.5, 108.0),
    );
    h.execute(&world, ImportModel::from_mesh("boss", boss));
    if with_stock {
        h.execute(
            &world,
            SetStock::new(
                &world,
                StockShape::Box {
                    dx: 101.0,
                    dy: 151.0,
                    dz: 108.0,
                },
                Location::default(),
            )
            .expect("stock"),
        );
    }
    add_face_mill(&world, &mut h);
    (world, h)
}

fn add_face_mill(world: &World, h: &mut History) {
    let em = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-1000-4FL")
        .map(|(_, t)| t)
        .expect("catalog");
    let face_mill = Tool {
        kind: ToolKind::BullNose,
        diameter: 50.0,
        corner_r: 4.0,
        flute_len: 40.0,
        shank_d: 25.0,
        center_cutting: false,
        ..em
    };
    h.execute(world, AddTool::new(world, TOOL, face_mill).expect("tool"));
}

pub(super) fn contour_params(lead: Lead, entry: Entry3D) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.3,
        clearance_z: Height::fixed(118.0),
        retract_z: Height::fixed(113.0),
        top_z: Height::fixed(103.425),
        bottom_z: Height::fixed(89.7),
        stepdown: 4.575,
        feed: 1500.0,
        plunge_feed: 500.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn generate(world: &World, lead: Lead, entry: Entry3D) -> Result<Toolpath, String> {
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("boss".into()),
        params: contour_params(lead, entry),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    match operation::generate(world, &op, "contour") {
        Ok((t, w)) => {
            let blocking: Vec<String> = w
                .iter()
                .filter(|w| w.blocks_post())
                .map(ToString::to_string)
                .collect();
            assert!(blocking.is_empty(), "verify blocks the path: {blocking:?}");
            Ok(t)
        }
        Err(e) => Err(e.to_string()),
    }
}

#[test]
fn outside_stock_plunge_and_arc_entries_generate_and_verify() {
    let (world, _h) = setup_world(true);
    // Lead Arc R20 puts the dive outside [-50.5, 50.5] x [-75.5, 75.5]
    // with the full D50 disc clear of the stock box.
    for entry in [Entry3D::Plunge, Entry3D::Arc] {
        let path = generate(&world, Lead::Arc { radius: 20.0 }, entry)
            .unwrap_or_else(|e| panic!("{entry:?} outside stock must generate cleanly, got: {e}"));
        assert!(!path.moves.is_empty(), "{entry:?}: empty path");
    }
}

#[test]
fn dive_whose_disc_overlaps_stock_still_refuses_non_centre_cutting_tool() {
    let (world, _h) = setup_world(true);
    // Lead::None sits at |X| = 65.3 or |Y| = 91.8: centre outside stock,
    // but the 25 mm tool radius overlaps the [-50.5, 50.5] x [-75.5, 75.5] box.
    for lead in [Lead::None, Lead::Arc { radius: 2.0 }] {
        let err = generate(&world, lead, Entry3D::Plunge)
            .expect_err("non-centre-cutting dive overlapping stock must be refused");
        assert!(
            err.contains(CENTER_CUT_REFUSAL),
            "expected {CENTER_CUT_REFUSAL}, got: {err}"
        );
    }
}

#[test]
fn without_declared_stock_outside_boss_still_refuses() {
    let (world, _h) = setup_world(false);
    for entry in [Entry3D::Plunge, Entry3D::Arc] {
        let err = generate(&world, Lead::Arc { radius: 20.0 }, entry)
            .expect_err("without declared stock an outside lead cannot prove an air plunge");
        assert!(
            err.contains(CENTER_CUT_REFUSAL),
            "expected {CENTER_CUT_REFUSAL}, got: {err}"
        );
    }
}

#[test]
fn unknown_stock_fidelity_cannot_prove_outside_lead_clearance() {
    let (world, mut h) = setup_world(false);
    h.execute(
        &world,
        ImportModel::from_mesh(
            "stock-source",
            cube(
                Point3::new(-40.0, -66.5, 0.0),
                Point3::new(40.0, 66.5, 108.0),
            ),
        )
        .with_fidelity(Some(camcraft_app::model_fidelity::UNKNOWN_MM)),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::FromModel {
                source: "stock-source".into(),
            },
            Location::default(),
        )
        .expect("stock copy with unknown fidelity"),
    );
    let err = generate(&world, Lead::Arc { radius: 20.0 }, Entry3D::Plunge)
        .expect_err("unknown stock fidelity cannot prove an outside air entry");
    assert!(
        err.contains(CENTER_CUT_REFUSAL),
        "expected {CENTER_CUT_REFUSAL}, got: {err}"
    );
}

#[test]
fn declared_stock_as_operation_source_keeps_air_entry() {
    let (world, _h) = setup_world(true);
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Stock,
        params: contour_params(Lead::Arc { radius: 20.0 }, Entry3D::Plunge),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let (path, warnings) = operation::generate(&world, &op, "contour")
        .expect("declared stock used as material still supplies the stock cover");
    assert!(!path.moves.is_empty());
    assert!(
        !warnings.iter().any(|warning| warning.blocks_post()),
        "{warnings:?}"
    );
}

#[test]
fn true_cylinder_rim_between_mesh_chords_refuses_non_centre_cutting_dive() {
    let world = new_world();
    let mut h = History::default();
    let angle = std::f64::consts::PI / 32.0;
    let (x, y) = (149.7 * angle.cos(), 149.7 * angle.sin());
    h.execute(
        &world,
        ImportModel::from_mesh(
            "boss",
            cube(
                Point3::new(x - 0.05, y - 0.05, 0.0),
                Point3::new(x + 0.05, y + 0.05, 108.0),
            ),
        ),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder {
                diameter: 300.0,
                height: 108.0,
            },
            Location::default(),
        )
        .expect("cylinder stock"),
    );
    let em = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-1000-4FL")
        .map(|(_, t)| t)
        .expect("catalog");
    let tool = Tool {
        diameter: 0.1,
        shank_d: 0.1,
        center_cutting: false,
        ..em
    };
    h.execute(
        &world,
        AddTool::new(&world, TOOL, tool).expect("small non-centre-cutting tool"),
    );
    let mut params = contour_params(Lead::None, Entry3D::Plunge);
    if let OpParams::Contour {
        stock_to_leave,
        tolerance,
        ..
    } = &mut params
    {
        *stock_to_leave = 0.0;
        *tolerance = 0.001;
    }
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("boss".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let err = operation::generate(&world, &op, "contour")
        .expect_err("a tool over true round stock cannot plunge through the mesh chord gap");
    assert!(
        err.to_string().contains(CENTER_CUT_REFUSAL),
        "expected {CENTER_CUT_REFUSAL}, got: {err}"
    );
}

#[test]
fn thin_stock_flange_between_projection_samples_refuses_non_centre_cutting_dive() {
    let world = new_world();
    let mut h = History::default();
    let column = cube(
        Point3::new(-40.0, -40.0, 0.0),
        Point3::new(40.0, 40.0, 16.0),
    );
    h.execute(&world, ImportModel::from_mesh("boss", column.clone()));
    // Sixteen interior samples are at Z0.5, 1.5, ..., 15.5. This flange is
    // between those planes, but the final dive to Z6 still passes through it.
    let flange = cube(
        Point3::new(-130.0, -130.0, 7.0),
        Point3::new(130.0, 130.0, 7.1),
    );
    let facets = column
        .facets
        .iter()
        .chain(flange.facets.iter())
        .copied()
        .collect();
    h.execute(
        &world,
        ImportModel::from_mesh("stock-source", Mesh::from_facets(facets)),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::FromModel {
                source: "stock-source".into(),
            },
            Location::default(),
        )
        .expect("stock"),
    );
    add_face_mill(&world, &mut h);
    let mut params = contour_params(Lead::Perpendicular { length: 35.0 }, Entry3D::Plunge);
    if let OpParams::Contour {
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        ..
    } = &mut params
    {
        *clearance_z = Height::fixed(26.0);
        *retract_z = Height::fixed(21.0);
        *top_z = Height::fixed(16.0);
        *bottom_z = Height::fixed(6.0);
        *stepdown = 5.0;
    }
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("boss".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let err = operation::generate(&world, &op, "contour").expect_err(
        "a thin stock flange between sampled planes must still block a non-centre-cutting dive",
    );
    assert!(
        err.to_string().contains(CENTER_CUT_REFUSAL),
        "expected {CENTER_CUT_REFUSAL}, got: {err}"
    );
}
