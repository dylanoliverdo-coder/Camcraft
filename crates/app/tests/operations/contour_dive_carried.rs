//! #5438 (reviews of #5461): the 2D Contour dive check in a setup that takes
//! the stock an earlier setup leaves (#319). The air proof of a dive by a
//! tool that is not centre-cutting must hold the TRUE incoming stock on each
//! carried path: its uncut block, grown by its mesh error, next to the
//! declared stock. A bound that is not known refuses the dive by name.
//!
//! Provenance: published CAM practice (axial plunges by non-centre-cutting
//! cutters only clear of stock); our own fixtures.
//!
//! Gate map: covers app::operation (job, carried_stock, contour_stock,
//! generate), geometry::stock_cover, motion::plunge_law.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupStockSource, SetStock, SetWcsOrigin,
};
use camcraft_app::geometry::{Point3, cube, quat_from_yaw};
use camcraft_app::machining2d::Lead;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_motion::approach::CENTER_CUT_REFUSAL;

use super::contour_dive_stock::{TOOL, contour_params};

/// A 20 x 20 x 108 block at the origin.
pub(super) fn small_block() -> (StockShape, Location) {
    (square(20.0), Location::default())
}

/// A square block of side `side`, 108 high, at the origin.
fn square(side: f64) -> StockShape {
    StockShape::Box {
        dx: side,
        dy: side,
        dz: 108.0,
    }
}

/// A D300 bar yawed half a mesh segment, so the flat of a chord faces +X:
/// its mesh ends at X149.28, the true bar at X150.
fn yawed_bar() -> (StockShape, Location) {
    (
        StockShape::Cylinder {
            diameter: 300.0,
            height: 108.0,
        },
        Location {
            rot: quat_from_yaw(std::f64::consts::PI / 32.0),
            ..Default::default()
        },
    )
}

/// Setup1 holds `first`, faced once. Setup2 takes the stock that Setup1
/// leaves and declares `second`. A D0.1 tool that is not centre-cutting
/// contours a boss at X149.7 in Setup2; its dive is at X149.79.
/// `prepare` runs first (a model for a stock copy). Returns the path with
/// its warnings, or the refusal.
fn carried_dive(
    first: (StockShape, Location),
    second: (StockShape, Location),
    prepare: impl FnOnce(&World, &mut History),
) -> Result<(Toolpath, Vec<String>), String> {
    carried_dive_in(first, second, prepare, |_, _| {})
}

/// [`carried_dive`], with `place` run on Setup2 once its stock is declared.
pub(super) fn carried_dive_in(
    first: (StockShape, Location),
    second: (StockShape, Location),
    prepare: impl FnOnce(&World, &mut History),
    place: impl FnOnce(&World, &mut History),
) -> Result<(Toolpath, Vec<String>), String> {
    let world = new_world();
    let mut h = History::default();
    prepare(&world, &mut h);
    h.execute(
        &world,
        ImportModel::from_mesh(
            "boss",
            cube(
                Point3::new(149.65, -0.05, 0.0),
                Point3::new(149.75, 0.05, 108.0),
            ),
        ),
    );
    h.execute(
        &world,
        SetStock::new(&world, first.0, first.1).expect("stock of Setup1"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("Setup1"),
    );
    // One cut in Setup1, so that the chain of Setup2 crosses a carried boundary.
    let (em_name, em) = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-1000-4FL")
        .expect("catalog");
    h.execute(
        &world,
        AddTool::new(&world, em_name, em.clone()).expect("end mill"),
    );
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(120.0),
        cut_z: Height::fixed(107.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", em_name, SrcRef::Stock, face).expect("face"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Face1").expect("generate the face"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"),
    );
    h.execute(
        &world,
        SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious)
            .expect("Setup2 takes the stock that Setup1 leaves"),
    );
    h.execute(
        &world,
        SetStock::new(&world, second.0, second.1).expect("declared stock of Setup2"),
    );
    place(&world, &mut h);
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
    let src = SrcRef::Entity("boss".into());
    h.execute(
        &world,
        CreateOperation::new(&world, "contour", TOOL, src.clone(), params.clone())
            .expect("the contour of Setup2"),
    );
    let op = Operation {
        tool: TOOL.into(),
        src,
        params,
        stamp: None,
        setup: Some("Setup2".into()),
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    operation::generate(&world, &op, "contour")
        .map(|(path, warnings)| (path, warnings.iter().map(ToString::to_string).collect()))
        .map_err(|e| e.to_string())
}

/// The refusal of a carried dive. A path that generates fails the test with
/// its reading: the first feed move down and the warnings.
pub(super) fn refusal(outcome: Result<(Toolpath, Vec<String>), String>, why: &str) -> String {
    match outcome {
        Err(e) => e,
        Ok((path, warnings)) => {
            let dive = path
                .moves
                .iter()
                .find(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9)
                .map(|m| {
                    format!(
                        "X{:.3} Y{:.3} from Z{:.3} to Z{:.3}",
                        m.to.x, m.to.y, m.from.z, m.to.z
                    )
                });
            panic!(
                "{why}: the path generated ({} moves, first feed down {dive:?}, warnings {warnings:?})",
                path.moves.len()
            );
        }
    }
}

pub(super) fn assert_centre_cut_refusal(err: &str) {
    assert!(
        err.contains(CENTER_CUT_REFUSAL),
        "expected {CENTER_CUT_REFUSAL}, got: {err}"
    );
}

#[test]
fn carried_rotated_cylinder_keeps_mesh_chord_allowance() {
    let err = refusal(
        carried_dive(small_block(), yawed_bar(), |_, _| {}),
        "a carried enclosing box cannot prove air between a mesh chord and the true round stock",
    );
    assert_centre_cut_refusal(&err);
}

#[test]
fn carried_incoming_rotated_cylinder_keeps_its_mesh_chord_allowance() {
    let err = refusal(
        carried_dive(yawed_bar(), small_block(), |_, _| {}),
        "a box around the incoming mesh cannot prove air inside the true incoming round stock",
    );
    assert_centre_cut_refusal(&err);
}

/// Third review of #5461: the declared box ends at X149.5 and holds the
/// MESH of the incoming yawed bar (X149.28), so nothing is substituted.
/// The true bar ends at X150: the dive at X149.79 is inside it.
#[test]
fn carried_true_round_past_covering_declared_box_refuses() {
    let err = refusal(
        carried_dive(yawed_bar(), (square(299.0), Location::default()), |_, _| {}),
        "a declared box that holds only the incoming mesh cannot prove air inside the true incoming round stock",
    );
    assert_centre_cut_refusal(&err);
}

/// The same shortcut with an incoming stock whose mesh error is not known:
/// its mesh (to X149) is inside the declared box (to X149.5), and nothing
/// bounds the true stock behind that mesh.
#[test]
fn carried_unknown_incoming_fidelity_inside_declared_box_refuses() {
    let copy = (
        StockShape::FromModel {
            source: "stock-source".into(),
        },
        Location::default(),
    );
    let outcome = carried_dive(copy, (square(299.0), Location::default()), |world, h| {
        h.execute(
            world,
            ImportModel::from_mesh(
                "stock-source",
                cube(
                    Point3::new(-149.0, -149.0, 0.0),
                    Point3::new(149.0, 149.0, 108.0),
                ),
            )
            .with_fidelity(Some(camcraft_app::model_fidelity::UNKNOWN_MM)),
        );
    });
    let err = refusal(
        outcome,
        "an incoming stock of unknown fidelity cannot be proven inside the declared box",
    );
    assert_centre_cut_refusal(&err);
}

/// The declared box is yawed 30 degrees: its world bounds (to X150.26) hold
/// the incoming 300 x 300 block, but the box itself ends at X127 on the X
/// axis. The dive at X149.79 is beside the declared box and inside the
/// incoming block.
#[test]
fn carried_block_beside_yawed_declared_box_refuses() {
    let yawed = (
        square(220.0),
        Location {
            rot: quat_from_yaw(std::f64::consts::PI / 6.0),
            ..Default::default()
        },
    );
    let err = refusal(
        carried_dive((square(300.0), Location::default()), yawed, |_, _| {}),
        "the world bounds of a yawed declared box cannot prove air inside the incoming block",
    );
    assert_centre_cut_refusal(&err);
}

/// The WCS of Setup2 is yawed 30 degrees, so the generator works in a
/// turned frame (#760). The incoming 300 x 20 bar must turn with the stock:
/// a cover left in the setup frame would read the dive at X149.79 as air.
#[test]
fn carried_block_turns_with_a_yawed_wcs() {
    let bar = StockShape::Box {
        dx: 300.0,
        dy: 20.0,
        dz: 108.0,
    };
    let outcome = carried_dive_in(
        (bar, Location::default()),
        small_block(),
        |_, _| {},
        |world, h| {
            let yawed = Location {
                rot: quat_from_yaw(std::f64::consts::PI / 6.0),
                ..Default::default()
            };
            h.execute(
                world,
                SetWcsOrigin::for_setup(world, Some("Setup2"), yawed).expect("yawed WCS of Setup2"),
            );
        },
    );
    let err = refusal(
        outcome,
        "the incoming block must follow the stock into the frame of a yawed WCS",
    );
    assert_centre_cut_refusal(&err);
}

/// The proof still acquits a dive in real air: a small incoming block and a
/// declared box that both end before X149.5, with no mesh error.
#[test]
fn carried_box_inside_declared_box_keeps_the_air_dive() {
    let (path, warnings) = carried_dive(
        small_block(),
        (square(299.0), Location::default()),
        |_, _| {},
    )
    .unwrap_or_else(|e| {
        panic!("a dive clear of the declared box and the incoming block must generate, got: {e}")
    });
    assert!(!path.moves.is_empty());
    assert!(warnings.is_empty(), "{warnings:?}");
}
